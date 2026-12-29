use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

#[cfg(not(target_os = "linux"))]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
#[cfg(not(target_os = "linux"))]
use cpal::SampleFormat;
use qingyu_core::ui_text;

pub(crate) const TARGET_SAMPLE_RATE: u32 = 16_000;
const METER_BARS: usize = 24;
const METER_WINDOW_SAMPLES: usize = 667; // ~24 Hz at 16 kHz
const MIN_RECORDING_SECS: f32 = 0.25;
const IDLE_BAR_LEVEL: f32 = 0.12;
const ACTIVE_BAR_LEVEL: f32 = 0.14;
const MIN_BAR_LEVEL: f32 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicPermissionStatus {
    Granted,
    Denied,
    Restricted,
    Unknown,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AudioLevelSample {
    pub level: f32,
    pub elapsed_secs: f32,
}

#[derive(Debug, Clone)]
pub struct RecordedAudio {
    pub path: PathBuf,
    pub duration_secs: f32,
    /// The microphone or the disk failed before `stop()`; the file holds what came before.
    pub interrupted: bool,
}

struct MeterState {
    bars: [f32; METER_BARS],
    current_level: f32,
    started_at: Option<Instant>,
}

impl Default for MeterState {
    fn default() -> Self {
        Self {
            bars: [IDLE_BAR_LEVEL; METER_BARS],
            current_level: 0.0,
            started_at: None,
        }
    }
}

struct ActiveCapture {
    stop_tx: mpsc::Sender<()>,
    path: PathBuf,
    failed: Arc<AtomicBool>,
    handle: JoinHandle<Result<(PathBuf, f32), String>>,
}

pub struct AudioRecorder {
    recording: Arc<AtomicBool>,
    preserve_on_panic: AtomicBool,
    meter: Arc<Mutex<MeterState>>,
    active: Mutex<Option<ActiveCapture>>,
}

impl Default for AudioRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioRecorder {
    pub fn new() -> Self {
        Self {
            recording: Arc::new(AtomicBool::new(false)),
            preserve_on_panic: AtomicBool::new(false),
            meter: Arc::new(Mutex::new(MeterState::default())),
            active: Mutex::new(None),
        }
    }

    /// Controls whether an active recording should be finalized and renamed to `recovered-*.wav`
    /// instead of deleted if the owning thread unwinds during a panic. Keep `false` for private apps.
    pub fn set_preserve_on_panic(&self, preserve: bool) {
        self.preserve_on_panic.store(preserve, Ordering::Release);
    }

    pub fn check_permission() -> MicPermissionStatus {
        #[cfg(windows)]
        {
            use crate::win_util::reg_read_string_hkcu;
            const BASE: &str =
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
            const NON_PACKAGED: &str =
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged";
            let global = reg_read_string_hkcu(BASE, "Value");
            if global
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case("Deny"))
            {
                return MicPermissionStatus::Denied;
            }
            let desktop = reg_read_string_hkcu(NON_PACKAGED, "Value");
            if desktop
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case("Deny"))
            {
                return MicPermissionStatus::Denied;
            }
            if global
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case("Allow"))
                || desktop
                    .as_deref()
                    .is_some_and(|v| v.eq_ignore_ascii_case("Allow"))
            {
                return MicPermissionStatus::Granted;
            }
            MicPermissionStatus::Unknown
        }
        #[cfg(not(windows))]
        {
            // Never trigger a macOS microphone permission sheet on passive checks.
            MicPermissionStatus::Unknown
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn has_input_device() -> bool {
        cpal::default_host().default_input_device().is_some()
    }

    #[cfg(target_os = "linux")]
    pub fn has_input_device() -> bool {
        !crate::linux_capture::installed().is_empty()
    }

    /// `private` recordings get their own file prefix, so they are never kept past this run.
    pub fn start(&self, private: bool) -> Result<(), String> {
        let mut active_guard = self.active.lock().map_err(|_| ui_text("录音状态锁异常"))?;
        if active_guard.is_some() && self.recording.load(Ordering::Acquire) {
            return Ok(());
        }
        // Clean up any stale finished thread if present.
        if let Some(prev) = active_guard.take() {
            let _ = prev.stop_tx.send(());
            let _ = prev.handle.join();
            Self::cleanup_file(&prev.path);
        }

        if Self::check_permission() == MicPermissionStatus::Denied {
            return Err(ui_text(
                "尚未获得麦克风权限，请在「权限与隐私」或系统设置中授权后再录音。",
            ));
        }

        let temp_dir = Self::audio_temp_dir();
        create_private_dir(&temp_dir)?;
        let prefix = if private { PRIVATE_PREFIX } else { RECORDING_PREFIX };
        let path = temp_dir.join(format!("{prefix}{}.wav", uuid::Uuid::new_v4()));
        let worker_path = path.clone();
        let failed = Arc::new(AtomicBool::new(false));
        let worker_failed = Arc::clone(&failed);

        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);
        let meter = Arc::clone(&self.meter);
        let recording_flag = Arc::clone(&self.recording);

        let handle = std::thread::Builder::new()
            .name("qingyu-audio-capture".to_string())
            .spawn(move || {
                let res = run_capture_worker(&worker_path, ready_tx, stop_rx, meter, &recording_flag, worker_failed);
                recording_flag.store(false, Ordering::Release);
                res
            })
            .map_err(|e| qingyu_core::ui_text_fmt("无法启动录音线程：{0}", &[&e.to_string()]))?;

        match ready_rx.recv() {
            Ok(Ok(())) => {
                self.recording.store(true, Ordering::Release);
                *active_guard = Some(ActiveCapture {
                    stop_tx,
                    path,
                    failed,
                    handle,
                });
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = handle.join();
                if let Ok(mut m) = self.meter.lock() {
                    m.bars = [IDLE_BAR_LEVEL; METER_BARS];
                    m.current_level = 0.0;
                    m.started_at = None;
                }
                Self::cleanup_file(&path);
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                if let Ok(mut m) = self.meter.lock() {
                    m.bars = [IDLE_BAR_LEVEL; METER_BARS];
                    m.current_level = 0.0;
                    m.started_at = None;
                }
                Self::cleanup_file(&path);
                Err(ui_text("无法启动麦克风录音，请检查当前默认输入设备。"))
            }
        }
    }

    pub fn stop(&self) -> Result<Option<RecordedAudio>, String> {
        let capture = self.active.lock().ok().and_then(|mut g| g.take());
        self.recording.store(false, Ordering::Release);
        self.preserve_on_panic.store(false, Ordering::Release);
        if let Ok(mut m) = self.meter.lock() {
            m.bars = [IDLE_BAR_LEVEL; METER_BARS];
            m.current_level = 0.0;
            m.started_at = None;
        }
        let Some(capture) = capture else {
            return Ok(None);
        };
        let _ = capture.stop_tx.send(());
        let outcome = match capture.handle.join() {
            Ok(res) => res,
            Err(_) => {
                Self::cleanup_file(&capture.path);
                return Err(ui_text("录音线程异常终止"));
            }
        };
        match outcome {
            Ok((path, duration_secs)) => {
                if duration_secs < MIN_RECORDING_SECS {
                    Self::cleanup_file(&path);
                    Ok(None)
                } else {
                    Ok(Some(RecordedAudio {
                        path,
                        duration_secs,
                        interrupted: capture.failed.load(Ordering::Acquire),
                    }))
                }
            }
            Err(err) => {
                Self::cleanup_file(&capture.path);
                Err(err)
            }
        }
    }

    pub fn cancel(&self) {
        if let Ok(Some(rec)) = self.stop() {
            Self::cleanup_file(&rec.path);
        }
    }

    pub fn current_path(&self) -> Option<PathBuf> {
        self.active.lock().ok()?.as_ref().map(|capture| capture.path.clone())
    }

    /// True once the microphone or the disk failed. Nothing more is being recorded.
    pub fn is_interrupted(&self) -> bool {
        self.active
            .lock()
            .is_ok_and(|g| g.as_ref().is_some_and(|c| c.failed.load(Ordering::Acquire)))
    }

    pub fn is_recording(&self) -> bool {
        self.recording.load(Ordering::Acquire)
    }

    pub fn elapsed_secs(&self) -> f32 {
        if !self.is_recording() {
            return 0.0;
        }
        self.meter
            .lock()
            .ok()
            .and_then(|m| m.started_at.map(|t| t.elapsed().as_secs_f32()))
            .unwrap_or(0.0)
    }

    pub fn meter_bars(&self) -> [f32; METER_BARS] {
        self.meter
            .lock()
            .map(|m| m.bars)
            .unwrap_or([IDLE_BAR_LEVEL; METER_BARS])
    }

    pub fn current_level(&self) -> f32 {
        self.meter.lock().map(|m| m.current_level).unwrap_or(0.0)
    }

    pub fn cleanup_file(path: &Path) {
        let _ = std::fs::remove_file(path);
    }

    #[cfg(not(target_os = "linux"))]
    pub fn audio_temp_dir() -> PathBuf {
        std::env::temp_dir().join("qingyu-audio")
    }

    /// `/tmp` is shared by everyone on the machine, and another user could own the folder first.
    #[cfg(target_os = "linux")]
    pub fn audio_temp_dir() -> PathBuf {
        dirs::cache_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("QingYuIME")
            .join("audio")
    }

    pub fn preserve_recording(path: &Path) -> Option<PathBuf> {
        preserve_recording_file(path)
    }

    pub fn list_recovered_files() -> Vec<PathBuf> {
        list_recovered_in(&Self::audio_temp_dir())
    }

    pub fn delete_recovered_files(paths: &[PathBuf]) -> usize {
        let dir = Self::audio_temp_dir();
        let mut removed = 0usize;
        for path in paths {
            if path.parent() != Some(dir.as_path()) {
                continue;
            }
            let valid_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| (n.starts_with("recovered-") || n.starts_with(PRIVATE_PREFIX)) && n.ends_with(".wav"));
            if valid_name
                && std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
                && std::fs::remove_file(path).is_ok()
            {
                removed += 1;
            }
        }
        removed
    }

    pub fn is_private_recording(path: &Path) -> bool {
        path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(PRIVATE_PREFIX))
    }

    /// Length of one of our 16 kHz mono PCM16 files, from its size.
    pub fn duration_ms(path: &Path) -> i64 {
        let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
        (bytes.saturating_sub(WAV_HEADER_BYTES) / 2 * 1000 / u64::from(TARGET_SAMPLE_RATE)) as i64
    }

    /// Removes stale or private recordings left behind by a crash or a killed process, and promotes
    /// non-empty fresh `rec-*.wav` files to `recovered-*.wav`. Only call this while holding
    /// the single-instance guard, so no other QingYu process can own a file in the directory.
    pub fn sweep_stale_temp_files() {
        sweep_recordings_in(&Self::audio_temp_dir());
    }
}

const RECOVERED_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const MIN_NONEMPTY_WAV_BYTES: u64 = 45;
const WAV_HEADER_BYTES: u64 = 44;
const RECORDING_PREFIX: &str = "rec-";
const PRIVATE_PREFIX: &str = "private-";

/// A killed process leaves the sizes from the last flush, so players see a shorter or empty file.
fn repair_wav_header(path: &Path) -> std::io::Result<()> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut file = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let len = file.metadata()?.len();
    let mut header = [0u8; WAV_HEADER_BYTES as usize];
    file.read_exact(&mut header)?;
    if &header[..4] != b"RIFF" || &header[8..16] != b"WAVEfmt " || &header[36..40] != b"data" {
        return Ok(());
    }
    let data = u32::try_from((len - WAV_HEADER_BYTES) & !1).unwrap_or(u32::MAX - 36);
    if header[40..44] == data.to_le_bytes() {
        return Ok(());
    }
    file.seek(SeekFrom::Start(4))?;
    file.write_all(&(data + 36).to_le_bytes())?;
    file.seek(SeekFrom::Start(40))?;
    file.write_all(&data.to_le_bytes())
}

fn preserve_recording_file(path: &Path) -> Option<PathBuf> {
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file()) {
        return None;
    }
    let name = path.file_name()?.to_str()?;
    if name.starts_with("recovered-") {
        return Some(path.to_path_buf());
    }
    let suffix = name.strip_prefix(RECORDING_PREFIX)?;
    if !suffix.ends_with(".wav") {
        return None;
    }
    let _ = repair_wav_header(path);
    let dest = path.with_file_name(format!("recovered-{suffix}"));
    std::fs::rename(path, &dest).ok()?;
    Some(dest)
}

fn list_recovered_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("recovered-") && n.ends_with(".wav"))
        })
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

/// Promotes non-empty fresh `rec-*.wav` regular files (left behind by a crash or killed
/// transcription/retry) to `recovered-*.wav`, and deletes empty/header-only `rec-*.wav`
/// as well as any `private-*.wav`, and `rec-*.wav` or `recovered-*.wav` older than 7 days. Returns how many
/// files were removed. Anything else (other files, sub-directories, symlinks) is left alone.
fn sweep_recordings_in(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let now = SystemTime::now();
    let mut removed = 0usize;
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let path = entry.path();
        let meta = entry.metadata().ok();
        let is_expired = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|m| now.duration_since(m).ok())
            .is_some_and(|age| age > RECOVERED_MAX_AGE);
        if name.starts_with(PRIVATE_PREFIX) && name.ends_with(".wav") {
            if std::fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        } else if name.starts_with(RECORDING_PREFIX) && name.ends_with(".wav") {
            let has_audio = meta.as_ref().is_some_and(|m| m.len() >= MIN_NONEMPTY_WAV_BYTES);
            if has_audio && !is_expired && preserve_recording_file(&path).is_some() {
                continue;
            }
            if std::fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        } else if name.starts_with("recovered-") && name.ends_with(".wav") && is_expired {
            if std::fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

impl Drop for AudioRecorder {
    fn drop(&mut self) {
        let keep = std::thread::panicking() && self.preserve_on_panic.load(Ordering::Acquire);
        if keep {
            if let Ok(Some(rec)) = self.stop() {
                let _ = preserve_recording_file(&rec.path);
            }
        } else {
            self.cancel();
        }
    }
}

fn create_private_dir(dir: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|e| qingyu_core::ui_text_fmt("无法创建临时录音目录：{0}", &[&e.to_string()]))
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir).map_err(|e| qingyu_core::ui_text_fmt("无法创建临时录音目录：{0}", &[&e.to_string()]))
    }
}

struct CaptureSink {
    writer: Option<hound::WavWriter<BufWriter<File>>>,
    resampler: MonoResampler,
    meter_acc: MeterAccumulator,
    scratch_mono: Vec<f32>,
    scratch_resampled: Vec<f32>,
    samples_written: u64,
    unflushed: usize,
    write_error: Option<String>,
    failed: Arc<AtomicBool>,
}

impl CaptureSink {
    fn new(
        writer: hound::WavWriter<BufWriter<File>>,
        src_rate: u32,
        channels: usize,
        meter: Arc<Mutex<MeterState>>,
        failed: Arc<AtomicBool>,
    ) -> Self {
        Self {
            writer: Some(writer),
            resampler: MonoResampler::with_low_pass(src_rate, TARGET_SAMPLE_RATE, channels),
            meter_acc: MeterAccumulator::new(meter),
            scratch_mono: Vec::with_capacity(2048),
            scratch_resampled: Vec::with_capacity(2048),
            samples_written: 0,
            unflushed: 0,
            write_error: None,
            failed,
        }
    }

    fn push_f32(&mut self, interleaved: &[f32]) {
        if self.write_error.is_some() {
            return;
        }
        self.scratch_resampled.clear();
        self.resampler
            .push_interleaved_with_scratch(interleaved, &mut self.scratch_mono, &mut self.scratch_resampled);
        self.meter_acc.push(&self.scratch_resampled);
        if let Some(writer) = self.writer.as_mut() {
            self.unflushed += self.scratch_resampled.len();
            // Flushing also updates the header, so a killed process leaves a playable file.
            let flush = self.unflushed >= TARGET_SAMPLE_RATE as usize;
            let result = self
                .scratch_resampled
                .iter()
                .try_for_each(|&s| writer.write_sample(f32_to_i16(s)))
                .and_then(|()| if flush { writer.flush() } else { Ok(()) });
            if let Err(e) = result {
                self.write_error = Some(qingyu_core::ui_text_fmt("写入录音文件失败：{0}", &[&e.to_string()]));
                self.failed.store(true, Ordering::Release);
                return;
            }
            if flush {
                self.unflushed = 0;
            }
            self.samples_written = self
                .samples_written
                .saturating_add(self.scratch_resampled.len() as u64);
        }
    }
}

/// The recording program writes 16 kHz mono PCM16 to its standard output, so nothing is resampled here.
#[cfg(target_os = "linux")]
fn run_capture_worker(
    path: &Path,
    ready_tx: mpsc::SyncSender<Result<(), String>>,
    stop_rx: mpsc::Receiver<()>,
    meter: Arc<Mutex<MeterState>>,
    recording_flag: &AtomicBool,
    failed: Arc<AtomicBool>,
) -> Result<(PathBuf, f32), String> {
    let opened = crate::linux_capture::open()
        .and_then(|source| create_wav_writer(path).map(|writer| (source, writer)));
    let (mut source, writer) = match opened {
        Ok(ready) => ready,
        Err(e) => {
            let _ = ready_tx.send(Err(e.clone()));
            return Err(e);
        }
    };
    if let Ok(mut m) = meter.lock() {
        m.bars = [ACTIVE_BAR_LEVEL; METER_BARS];
        m.current_level = ACTIVE_BAR_LEVEL;
        m.started_at = Some(Instant::now());
    }
    let mut sink = CaptureSink::new(writer, TARGET_SAMPLE_RATE, 1, meter, Arc::clone(&failed));
    recording_flag.store(true, Ordering::Release);
    let _ = ready_tx.send(Ok(()));

    let mut ended = false;
    loop {
        // A dropped sender means the recorder is gone, which also ends the recording.
        if !matches!(stop_rx.try_recv(), Err(mpsc::TryRecvError::Empty)) {
            break;
        }
        if ended {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        match source.next(Duration::from_millis(40)) {
            crate::linux_capture::Audio::Samples(samples) => sink.push_f32(&samples),
            crate::linux_capture::Audio::Nothing => {}
            crate::linux_capture::Audio::Ended => {
                failed.store(true, Ordering::Release);
                ended = true;
            }
        }
    }
    for samples in source.finish() {
        sink.push_f32(&samples);
    }

    let samples = sink.samples_written;
    let finalized = sink.writer.take().map_or(Ok(()), |writer| {
        writer
            .finalize()
            .map_err(|e| qingyu_core::ui_text_fmt("完成 WAV 文件头写入失败：{0}", &[&e.to_string()]))
    });
    if let Some(err) = sink.write_error.take().or(finalized.err()) {
        // The disk failed. Keep and transcribe whatever did reach it.
        let _ = repair_wav_header(path);
        let saved = AudioRecorder::duration_ms(path) as f32 / 1000.0;
        return if saved < MIN_RECORDING_SECS { Err(err) } else { Ok((path.to_path_buf(), saved)) };
    }
    Ok((path.to_path_buf(), samples as f32 / TARGET_SAMPLE_RATE as f32))
}

#[cfg(not(target_os = "linux"))]
fn run_capture_worker(
    path: &Path,
    ready_tx: mpsc::SyncSender<Result<(), String>>,
    stop_rx: mpsc::Receiver<()>,
    meter: Arc<Mutex<MeterState>>,
    recording_flag: &AtomicBool,
    failed: Arc<AtomicBool>,
) -> Result<(PathBuf, f32), String> {
    let host = cpal::default_host();
    let device = match host.default_input_device() {
        Some(d) => d,
        None => {
            let msg = ui_text("无法启动麦克风录音，请检查当前默认输入设备。");
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };
    let supported = match device.default_input_config() {
        Ok(c) => c,
        Err(e) => {
            let msg = qingyu_core::ui_text_fmt("无法读取默认麦克风配置：{0}", &[&e.to_string()]);
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };
    let sample_format = supported.sample_format();
    let src_rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let stream_config: cpal::StreamConfig = supported.into();

    let writer = match create_wav_writer(path) {
        Ok(w) => w,
        Err(e) => {
            let _ = ready_tx.send(Err(e.clone()));
            return Err(e);
        }
    };

    if let Ok(mut m) = meter.lock() {
        m.bars = [ACTIVE_BAR_LEVEL; METER_BARS];
        m.current_level = ACTIVE_BAR_LEVEL;
        m.started_at = Some(Instant::now());
    }
    let sink = Arc::new(Mutex::new(CaptureSink::new(writer, src_rate, channels, meter, Arc::clone(&failed))));
    let stream_err = Arc::new(Mutex::new(None::<String>));
    let err_slot = Arc::clone(&stream_err);
    let err_fn = move |err: cpal::StreamError| {
        failed.store(true, Ordering::Release);
        if let Ok(mut g) = err_slot.lock() {
            if g.is_none() {
                *g = Some(qingyu_core::ui_text_fmt("音频流中断：{0}", &[&err.to_string()]));
            }
        }
    };

    let build_res = match sample_format {
        SampleFormat::F32 => {
            let s = Arc::clone(&sink);
            device.build_input_stream(
                &stream_config,
                move |data: &[f32], _| {
                    if let Ok(mut guard) = s.lock() {
                        guard.push_f32(data);
                    }
                },
                err_fn,
                None,
            )
        }
        SampleFormat::I16 => {
            let s = Arc::clone(&sink);
            let mut conv = Vec::new();
            device.build_input_stream(
                &stream_config,
                move |data: &[i16], _| {
                    conv.clear();
                    conv.extend(data.iter().map(|&v| v as f32 / 32768.0));
                    if let Ok(mut guard) = s.lock() {
                        guard.push_f32(&conv);
                    }
                },
                err_fn,
                None,
            )
        }
        SampleFormat::U16 => {
            let s = Arc::clone(&sink);
            let mut conv = Vec::new();
            device.build_input_stream(
                &stream_config,
                move |data: &[u16], _| {
                    conv.clear();
                    conv.extend(data.iter().map(|&v| (v as f32 - 32768.0) / 32768.0));
                    if let Ok(mut guard) = s.lock() {
                        guard.push_f32(&conv);
                    }
                },
                err_fn,
                None,
            )
        }
        other => {
            let msg = qingyu_core::ui_text_fmt("不支持的麦克风采样格式：{0}", &[&format!("{other:?}")]);
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    let stream = match build_res {
        Ok(st) => st,
        Err(e) => {
            let msg = qingyu_core::ui_text_fmt("无法打开麦克风输入流：{0}", &[&e.to_string()]);
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    if let Err(e) = stream.play() {
        let msg = qingyu_core::ui_text_fmt("无法开始录制音频：{0}", &[&e.to_string()]);
        let _ = ready_tx.send(Err(msg.clone()));
        return Err(msg);
    }

    recording_flag.store(true, Ordering::Release);
    let _ = ready_tx.send(Ok(()));

    let _ = stop_rx.recv();
    drop(stream);

    let mut guard = sink.lock().map_err(|_| ui_text("录音写入锁异常"))?;
    let samples = guard.samples_written;
    let write_err = guard.write_error.take();
    let finalized = guard.writer.take().map_or(Ok(()), |writer| {
        writer
            .finalize()
            .map_err(|e| qingyu_core::ui_text_fmt("完成 WAV 文件头写入失败：{0}", &[&e.to_string()]))
    });
    drop(guard);

    if let Some(err) = write_err.or(finalized.err()) {
        // The disk failed. Keep and transcribe whatever did reach it.
        let _ = repair_wav_header(path);
        let saved = AudioRecorder::duration_ms(path) as f32 / 1000.0;
        return if saved < MIN_RECORDING_SECS { Err(err) } else { Ok((path.to_path_buf(), saved)) };
    }
    if samples == 0 {
        if let Some(err) = stream_err.lock().ok().and_then(|mut g| g.take()) {
            return Err(err);
        }
    }
    let duration_secs = samples as f32 / TARGET_SAMPLE_RATE as f32;
    Ok((path.to_path_buf(), duration_secs))
}

pub(crate) fn create_wav_writer(path: &Path) -> Result<hound::WavWriter<BufWriter<File>>, String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: TARGET_SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    hound::WavWriter::create(path, spec).map_err(|e| qingyu_core::ui_text_fmt("无法创建录音文件：{0}", &[&e.to_string()]))
}

#[inline]
pub(crate) fn f32_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Converts linear RMS amplitude (`0.0..=1.0`) to a normalized `0.10..=1.0` meter bar level,
/// matching `AudioRecorder.swift` (`-52..-2 dB`, `norm.powf(0.78)`).
pub(crate) fn rms_to_meter_level(rms: f32) -> f32 {
    let db = if rms > 1e-8 {
        20.0 * rms.log10()
    } else {
        -160.0
    };
    let clamped = db.clamp(-52.0, -2.0);
    let norm = ((clamped + 52.0) / 50.0).clamp(0.0, 1.0);
    norm.powf(0.78).max(MIN_BAR_LEVEL)
}

struct MeterAccumulator {
    meter: Arc<Mutex<MeterState>>,
    sum_sq: f64,
    count: usize,
}

impl MeterAccumulator {
    fn new(meter: Arc<Mutex<MeterState>>) -> Self {
        Self {
            meter,
            sum_sq: 0.0,
            count: 0,
        }
    }

    fn push(&mut self, samples: &[f32]) {
        for &s in samples {
            let v = s as f64;
            self.sum_sq += v * v;
            self.count += 1;
            if self.count >= METER_WINDOW_SAMPLES {
                let rms = (self.sum_sq / self.count as f64).sqrt() as f32;
                let level = rms_to_meter_level(rms);
                if let Ok(mut state) = self.meter.lock() {
                    state.bars.rotate_left(1);
                    state.bars[METER_BARS - 1] = level;
                    state.current_level = level;
                }
                self.sum_sq = 0.0;
                self.count = 0;
            }
        }
    }
}

/// Stateful mono downmixer + linear resampler preserving continuity across chunk boundaries.
pub(crate) struct MonoResampler {
    src_rate: u32,
    dst_rate: u32,
    channels: usize,
    pos: f64,
    prev_sample: Option<f32>,
    low_pass: Option<LowPass>,
}

/// Without this, everything above 8 kHz (most of "s", "sh" and "x") folds back into the speech band
/// when a 48 kHz microphone is reduced to 16 kHz.
struct LowPass {
    taps: Vec<f32>,
    history: Vec<f32>,
}

impl LowPass {
    const CUTOFF_HZ: f64 = 7_200.0;
    const HALF_WIDTH_SECS: f64 = 0.000_8;

    /// Windowed-sinc filter, normalized to pass steady signals unchanged.
    fn new(src_rate: u32) -> Self {
        let rate = f64::from(src_rate);
        let half = (Self::HALF_WIDTH_SECS * rate).ceil() as i32;
        let cutoff = 2.0 * Self::CUTOFF_HZ / rate;
        let mut taps: Vec<f64> = (-half..=half)
            .map(|i| {
                let x = f64::from(i);
                let sinc = if i == 0 {
                    cutoff
                } else {
                    (std::f64::consts::PI * cutoff * x).sin() / (std::f64::consts::PI * x)
                };
                sinc * (0.54 + 0.46 * (std::f64::consts::PI * x / f64::from(half)).cos())
            })
            .collect();
        let sum: f64 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t /= sum);
        Self {
            history: vec![0.0; taps.len() - 1],
            taps: taps.into_iter().map(|t| t as f32).collect(),
        }
    }

    fn apply(&mut self, mono: &mut [f32]) {
        let keep = self.history.len();
        self.history.extend_from_slice(mono);
        for (out, window) in mono.iter_mut().zip(self.history.windows(self.taps.len())) {
            *out = window.iter().zip(&self.taps).map(|(s, t)| s * t).sum();
        }
        self.history.drain(..self.history.len() - keep);
    }
}

impl MonoResampler {
    pub(crate) fn with_low_pass(src_rate: u32, dst_rate: u32, channels: usize) -> Self {
        let mut resampler = Self::new(src_rate, dst_rate, channels);
        resampler.low_pass = (src_rate > dst_rate).then(|| LowPass::new(src_rate));
        resampler
    }

    pub(crate) fn new(src_rate: u32, dst_rate: u32, channels: usize) -> Self {
        Self {
            src_rate: src_rate.max(1),
            dst_rate: dst_rate.max(1),
            channels: channels.max(1),
            pos: 0.0,
            prev_sample: None,
            low_pass: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn push_interleaved(&mut self, interleaved: &[f32], out: &mut Vec<f32>) {
        let mut scratch = Vec::new();
        self.push_interleaved_with_scratch(interleaved, &mut scratch, out);
    }

    pub(crate) fn push_interleaved_with_scratch(
        &mut self,
        interleaved: &[f32],
        mono: &mut Vec<f32>,
        out: &mut Vec<f32>,
    ) {
        mono.clear();
        let ch = self.channels;
        if ch == 1 {
            mono.extend_from_slice(interleaved);
        } else {
            let inv = 1.0 / ch as f32;
            for frame in interleaved.chunks_exact(ch) {
                let sum: f32 = frame.iter().copied().sum();
                mono.push(sum * inv);
            }
        }
        if mono.is_empty() {
            return;
        }
        if let Some(filter) = &mut self.low_pass {
            filter.apply(mono);
        }
        if self.src_rate == self.dst_rate {
            out.extend_from_slice(mono);
            self.prev_sample = mono.last().copied();
            return;
        }

        let step = self.src_rate as f64 / self.dst_rate as f64;
        let has_prev = self.prev_sample.is_some();
        let prev = self.prev_sample.unwrap_or(0.0);
        let total = mono.len() + usize::from(has_prev);
        let sample_at = |idx: usize| -> f32 {
            if has_prev {
                if idx == 0 {
                    prev
                } else {
                    mono[idx - 1]
                }
            } else {
                mono[idx]
            }
        };

        if total >= 2 {
            let limit = (total - 1) as f64;
            while self.pos < limit {
                let idx = self.pos as usize;
                let frac = (self.pos - idx as f64) as f32;
                let a = sample_at(idx);
                let b = sample_at(idx + 1);
                out.push(a + (b - a) * frac);
                self.pos += step;
            }
            self.pos -= limit;
        }
        self.prev_sample = Some(sample_at(total - 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_removes_only_our_recordings() {
        let dir = std::env::temp_dir().join(format!("qingyu-sweep-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("rec-folder.wav")).unwrap();
        for name in ["rec-1.wav", "rec-2.wav", "rec-1.txt", "notes.wav", "rec-1.wav.bak"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }

        assert_eq!(sweep_recordings_in(&dir), 2);
        assert!(!dir.join("rec-1.wav").exists());
        assert!(!dir.join("rec-2.wav").exists());
        for kept in ["rec-folder.wav", "rec-1.txt", "notes.wav", "rec-1.wav.bak"] {
            assert!(dir.join(kept).exists(), "{kept} must be kept");
        }
        let rec = dir.join("rec-panic.wav");
        std::fs::write(&rec, b"audio").unwrap();
        let recovered = preserve_recording_file(&rec).expect("renamed");
        assert_eq!(recovered.file_name().unwrap(), "recovered-panic.wav");
        assert!(!rec.exists() && recovered.exists());
        assert_eq!(sweep_recordings_in(&dir), 0, "fresh recovered recording must be kept");
        assert!(recovered.exists());

        let mid = dir.join("rec-mid.wav");
        std::fs::write(&mid, vec![0u8; 64]).unwrap();
        assert_eq!(sweep_recordings_in(&dir), 0, "non-empty fresh rec should be promoted");
        assert!(!mid.exists());
        assert!(dir.join("recovered-mid.wav").exists());
        assert_eq!(list_recovered_in(&dir).len(), 2);

        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(sweep_recordings_in(&dir), 0, "a missing folder is not an error");
    }

    #[test]
    fn downmix_stereo_to_mono_and_resample_48k_to_16k() {
        let mut r = MonoResampler::new(48_000, 16_000, 2);
        // 10 stereo frames: (0.0, 0.2), (0.2, 0.4), ... -> mono averages 0.1, 0.3, ...
        let mut stereo = Vec::new();
        for i in 0..10 {
            let v = i as f32 * 0.1;
            stereo.push(v);
            stereo.push(v);
        }
        let mut out = Vec::new();
        // Feed in two split chunks to verify boundary continuity.
        r.push_interleaved(&stereo[..10], &mut out);
        r.push_interleaved(&stereo[10..], &mut out);
        assert_eq!(out.len(), 3);
        assert!((out[0] - 0.0).abs() < 1e-5);
        assert!((out[1] - 0.3).abs() < 1e-5);
        assert!((out[2] - 0.6).abs() < 1e-5);
    }

    #[test]
    fn resample_44100_to_16000_approximates_expected_length() {
        let mut r = MonoResampler::new(44_100, 16_000, 1);
        let input = vec![0.5f32; 44_100];
        let mut out = Vec::new();
        for chunk in input.chunks(512) {
            r.push_interleaved(chunk, &mut out);
        }
        assert!((out.len() as i32 - 16_000).abs() <= 2);
        assert!(out.iter().all(|&v| (v - 0.5).abs() < 1e-4));
    }

    #[test]
    fn low_pass_keeps_speech_and_stops_aliasing() {
        let level = |rate: u32, hz: f32| {
            let mut r = MonoResampler::with_low_pass(rate, 16_000, 1);
            let tone: Vec<f32> = (0..rate).map(|i| (i as f32 / rate as f32 * std::f32::consts::TAU * hz).sin()).collect();
            let mut out = Vec::new();
            // Uneven chunks: the filter must carry its history across callbacks.
            for chunk in tone.chunks(481) {
                r.push_interleaved(chunk, &mut out);
            }
            let tail = &out[1000..];
            (tail.iter().map(|v| v * v).sum::<f32>() / tail.len() as f32).sqrt() * std::f32::consts::SQRT_2
        };
        for rate in [44_100, 48_000, 96_000] {
            for hz in [200.0, 1_000.0, 4_000.0] {
                assert!((level(rate, hz) - 1.0).abs() < 0.06, "{hz} Hz must pass at {rate}");
            }
            for hz in [10_000.0, 13_000.0] {
                assert!(level(rate, hz) < 0.05, "{hz} Hz must not alias at {rate}: {}", level(rate, hz));
            }
        }
    }

    #[test]
    fn interrupted_recordings_stay_playable_and_private_ones_do_not_survive() {
        let dir = std::env::temp_dir().join(format!("qingyu-crash-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["rec-a.wav", "private-a.wav"] {
            let mut w = create_wav_writer(&dir.join(name)).unwrap();
            for _ in 0..TARGET_SAMPLE_RATE { w.write_sample(1i16).unwrap(); }
            w.flush().unwrap();
            for _ in 0..TARGET_SAMPLE_RATE { w.write_sample(1i16).unwrap(); }
            // A killed process never finalizes; copy what reached the disk before the writer does.
            std::fs::copy(dir.join(name), dir.join("killed")).unwrap();
            drop(w);
            std::fs::rename(dir.join("killed"), dir.join(name)).unwrap();
        }
        let on_disk = std::fs::metadata(dir.join("rec-a.wav")).unwrap().len();
        assert!(on_disk > 44 + 32_000, "the second half was partly written");
        assert_eq!(hound::WavReader::open(dir.join("rec-a.wav")).unwrap().len(), 16_000);

        assert_eq!(sweep_recordings_in(&dir), 1, "only the private recording is removed");
        let kept = list_recovered_in(&dir);
        assert_eq!(kept.len(), 1);
        let samples = hound::WavReader::open(&kept[0]).unwrap().into_samples::<i16>();
        assert_eq!(samples.map(Result::unwrap).count() as u64, (on_disk - 44) / 2);
        assert_eq!(AudioRecorder::duration_ms(&kept[0]), ((on_disk - 44) / 32) as i64);
        assert!(AudioRecorder::is_private_recording(Path::new("/x/private-1.wav")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rms_meter_normalization_bounds_and_curve() {
        assert!((rms_to_meter_level(0.0) - 0.10).abs() < 1e-6);
        assert!((rms_to_meter_level(1e-6) - 0.10).abs() < 1e-6);
        assert!((rms_to_meter_level(1.0) - 1.0).abs() < 1e-6);
        // -27 dB is midpoint between -52 and -2 dB -> 0.5^0.78 ~= 0.58237
        let mid_rms = 10.0f32.powf(-27.0 / 20.0);
        assert!((rms_to_meter_level(mid_rms) - 0.5f32.powf(0.78)).abs() < 1e-4);
    }

    #[test]
    fn wav_writer_produces_16k_mono_pcm16() {
        let path = std::env::temp_dir().join(format!("qingyu-test-{}.wav", uuid::Uuid::new_v4()));
        {
            let mut w = create_wav_writer(&path).unwrap();
            for i in 0..4000 {
                let s = ((i as f32 / 16_000.0) * std::f32::consts::TAU * 440.0).sin() * 0.5;
                w.write_sample(f32_to_i16(s)).unwrap();
            }
            w.finalize().unwrap();
        }
        let reader = hound::WavReader::open(&path).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.sample_rate, 16_000);
        assert_eq!(spec.bits_per_sample, 16);
        assert_eq!(spec.sample_format, hound::SampleFormat::Int);
        assert_eq!(reader.len(), 4000);
        AudioRecorder::cleanup_file(&path);
        assert!(!path.exists());
    }

    #[test]
    fn meter_accumulator_shifts_24_bars() {
        let state = Arc::new(Mutex::new(MeterState::default()));
        let mut acc = MeterAccumulator::new(Arc::clone(&state));
        acc.push(&vec![0.8; METER_WINDOW_SAMPLES]);
        let g = state.lock().unwrap();
        assert!(g.bars[METER_BARS - 1] > 0.9);
        assert!((g.bars[0] - IDLE_BAR_LEVEL).abs() < 1e-6);
        assert!((g.current_level - g.bars[METER_BARS - 1]).abs() < 1e-6);
    }
}
