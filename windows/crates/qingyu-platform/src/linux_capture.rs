//! Records through `parec` (PulseAudio and PipeWire) or `arecord` (ALSA), which every desktop
//! distribution ships or offers. Linking their libraries would tie the binary to one distribution.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Name and arguments, best first. Both write raw 16 kHz mono PCM16 to standard output.
const PROGRAMS: [(&str, &[&str]); 2] = [
    (
        "parec",
        // Without a latency the server may hold back up to two seconds of sound.
        &["--raw", "--format=s16le", "--rate=16000", "--channels=1", "--latency-msec=30", "--client-name=QingYu"],
    ),
    ("arecord", &["-q", "-t", "raw", "-f", "S16_LE", "-r", "16000", "-c", "1", "--period-time=30000", "--buffer-time=240000"]),
];
/// A Bluetooth headset can take a second or two to switch to its microphone.
const FIRST_SOUND: Duration = Duration::from_secs(4);

pub enum Audio {
    Samples(Vec<f32>),
    Nothing,
    Ended,
}

pub struct Source {
    child: Child,
    blocks: mpsc::Receiver<Vec<f32>>,
    first: Option<Vec<f32>>,
}

/// The first executable called `name` in `PATH`.
pub fn find_program(name: &str) -> Option<PathBuf> {
    find_in(&std::env::var_os("PATH")?, name)
}

fn find_in(path: &std::ffi::OsStr, name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// The recording programs on this computer, best first.
pub fn installed() -> Vec<&'static str> {
    PROGRAMS.iter().map(|(name, _)| *name).filter(|name| find_program(name).is_some()).collect()
}

/// Starts the first program that delivers sound.
pub fn open() -> Result<Source, String> {
    let mut problem = None;
    for (name, args) in PROGRAMS {
        let Some(program) = find_program(name) else { continue };
        match start(&program, args) {
            Ok(source) => return Ok(source),
            // The first program is the usual one, so its message says the most.
            Err(reason) => problem = problem.or(Some(format!("无法开始录音（{name}）：{reason}"))),
        }
    }
    Err(problem.unwrap_or_else(|| {
        "没有找到录音程序。请安装 parec（Debian/Ubuntu/Fedora：pulseaudio-utils，Arch：libpulse）或 arecord（alsa-utils）".to_owned()
    }))
}

fn start(program: &Path, args: &[&str]) -> Result<Source, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut sound = child.stdout.take().ok_or("no output")?;
    let (tx, blocks) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 4096];
        let mut odd = None;
        while let Ok(count @ 1..) = sound.read(&mut buffer) {
            if tx.send(samples(&mut odd, &buffer[..count])).is_err() {
                return;
            }
        }
    });
    let opened = Instant::now();
    loop {
        match blocks.recv_timeout(Duration::from_millis(50)) {
            Ok(first) => return Ok(Source { child, blocks, first: Some(first) }),
            Err(mpsc::RecvTimeoutError::Timeout) if opened.elapsed() < FIRST_SOUND => {}
            Err(reason) => {
                let _ = child.kill();
                let _ = child.wait();
                if reason == mpsc::RecvTimeoutError::Timeout {
                    return Err("麦克风没有送来声音".to_owned());
                }
                let mut said = String::new();
                if let Some(mut errors) = child.stderr.take() {
                    let _ = errors.read_to_string(&mut said);
                }
                let line = said.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("程序自己退出了");
                return Err(line.chars().take(200).collect());
            }
        }
    }
}

/// A read can end in the middle of a sample; the spare byte waits for the next one.
fn samples(odd: &mut Option<u8>, bytes: &[u8]) -> Vec<f32> {
    let mut whole: Vec<u8> = Vec::with_capacity(bytes.len() + 1);
    whole.extend(odd.take());
    whole.extend_from_slice(bytes);
    if whole.len() % 2 == 1 {
        *odd = whole.pop();
    }
    whole.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect()
}

impl Source {
    pub fn next(&mut self, wait: Duration) -> Audio {
        if let Some(first) = self.first.take() {
            return Audio::Samples(first);
        }
        match self.blocks.recv_timeout(wait) {
            Ok(samples) => Audio::Samples(samples),
            Err(mpsc::RecvTimeoutError::Timeout) => Audio::Nothing,
            Err(mpsc::RecvTimeoutError::Disconnected) => Audio::Ended,
        }
    }

    /// Stops the program and returns what it had already recorded, so the last word is not cut off.
    pub fn finish(mut self) -> Vec<Vec<f32>> {
        let mut rest: Vec<Vec<f32>> = self.first.take().into_iter().collect();
        let until = Instant::now() + Duration::from_millis(80);
        while let Ok(block) = self.blocks.recv_timeout(until.saturating_duration_since(Instant::now())) {
            rest.push(block);
        }
        self.stop();
        rest.extend(self.blocks.try_iter());
        rest
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("qingyu-capture-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(name);
        std::fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    #[test]
    fn a_sample_split_between_two_reads_survives() {
        let mut odd = None;
        let mut out = samples(&mut odd, &[0x00, 0x40, 0x00]);
        out.extend(samples(&mut odd, &[0xc0, 0xff, 0x7f]));
        assert_eq!(out, [0.5, -0.5, 32767.0 / 32768.0]);
        assert_eq!(odd, None);
    }

    #[test]
    fn sound_arrives_until_the_program_is_stopped() {
        let program = script("steady", "while :; do printf '\\000\\100\\000\\100'; sleep 0.01; done");
        let mut source = start(&program, &[]).unwrap();
        assert!(matches!(source.next(Duration::from_secs(1)), Audio::Samples(s) if s[0] == 0.5));
        let rest: usize = source.finish().iter().map(Vec::len).sum();
        assert!(rest > 0, "the end of the recording is kept");
        std::fs::remove_dir_all(program.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_program_that_cannot_record_says_why() {
        let program = script("refused", "echo 'Connection failure: Connection refused' >&2; exit 1");
        assert_eq!(start(&program, &[]).err().unwrap(), "Connection failure: Connection refused");
        std::fs::remove_dir_all(program.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_microphone_that_goes_away_ends_the_sound() {
        let program = script("unplugged", "printf '\\000\\100'");
        let mut source = start(&program, &[]).unwrap();
        assert!(matches!(source.next(Duration::from_secs(1)), Audio::Samples(_)));
        assert!(matches!(source.next(Duration::from_secs(1)), Audio::Ended));
        std::fs::remove_dir_all(program.parent().unwrap()).unwrap();
    }

    #[test]
    fn only_executables_in_absolute_folders_count() {
        let program = script("recorder", ":");
        let dir = program.parent().unwrap();
        std::fs::write(dir.join("notes"), "x").unwrap();
        assert_eq!(find_in(dir.as_os_str(), "recorder"), Some(program.clone()));
        assert_eq!(find_in(dir.as_os_str(), "notes"), None);
        assert_eq!(find_in(std::ffi::OsStr::new("."), "Cargo.toml"), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
