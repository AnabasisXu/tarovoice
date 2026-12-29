//! One dictation: record, recognise, tidy up, hand over the text.
//!
//! A desktop shortcut can only start a program. The running dictation therefore listens on a socket,
//! and the next press of the shortcut tells it to finish.
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use qingyu_core::{ASREngineMode, ASRError, LocalQwenASRClient, LexiconStore, TranscribeRequest};
use qingyu_platform::{AudioRecorder, RecordedAudio};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tokio::signal::unix::{signal, SignalKind};
use tokio::sync::mpsc;

use super::desktop::{notify, one_line, Desktop};
use super::{Context, DictateOptions};

/// Desktops repeat a shortcut while its keys are held. A press this soon after the last one is that repeat.
const KEY_REPEAT: Duration = Duration::from_millis(700);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    Finish,
    Cancel,
}

/// What a running dictation answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Done,
    /// The recording is over and the text is on its way.
    Busy,
}

/// Status for the person dictating. Text never goes through here: a desktop may log what a shortcut prints.
struct Voice {
    popups: bool,
}

impl Voice {
    fn say(&self, message: &str) {
        eprintln!("{message}");
        if self.popups {
            notify(message);
        }
    }
}

fn run_folder(context: &Context) -> PathBuf {
    match (&context.data_dir, std::env::var_os("XDG_RUNTIME_DIR").filter(|d| Path::new(d).is_dir())) {
        (Some(dir), _) => dir.clone(),
        (None, Some(dir)) => PathBuf::from(dir),
        (None, None) => LexiconStore::default_data_directory(),
    }
}

pub async fn ask(context: &Context, ask: Ask) -> ExitCode {
    match send(&run_folder(context).join("qingyu-cli.sock"), ask).await {
        Some(Answer::Done) => ExitCode::SUCCESS,
        Some(Answer::Busy) => {
            eprintln!("录音已经结束，正在识别");
            ExitCode::SUCCESS
        }
        None => {
            eprintln!("现在没有在录音");
            ExitCode::FAILURE
        }
    }
}

async fn send(socket: &Path, ask: Ask) -> Option<Answer> {
    let mut stream = UnixStream::connect(socket).await.ok()?;
    let word: &[u8] = if ask == Ask::Finish { b"finish" } else { b"cancel" };
    stream.write_all(word).await.ok()?;
    stream.shutdown().await.ok()?;
    let mut answer = String::new();
    let _ = tokio::time::timeout(Duration::from_secs(2), stream.read_to_string(&mut answer)).await;
    Some(if answer == "busy" { Answer::Busy } else { Answer::Done })
}

/// The socket of the running dictation. Its file goes away with it.
struct Desk {
    path: PathBuf,
    recording: Arc<AtomicBool>,
    asks: mpsc::Receiver<Ask>,
}

impl Desk {
    /// None when another dictation is running.
    async fn open(path: PathBuf) -> Result<Option<Self>, String> {
        let failed = |e: std::io::Error| format!("无法开始：{}（{e}）", path.display());
        let listener = match UnixListener::bind(&path) {
            Ok(listener) => listener,
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                if UnixStream::connect(&path).await.is_ok() {
                    return Ok(None);
                }
                // Left behind by a dictation that was killed.
                std::fs::remove_file(&path).map_err(failed)?;
                UnixListener::bind(&path).map_err(failed)?
            }
            Err(e) => return Err(failed(e)),
        };
        let recording = Arc::new(AtomicBool::new(true));
        let (tx, asks) = mpsc::channel(4);
        tokio::spawn(serve(listener, Arc::clone(&recording), tx));
        Ok(Some(Self { path, recording, asks }))
    }

    /// Resolves only for a request to give up.
    async fn cancelled(&mut self) {
        loop {
            match self.asks.recv().await {
                Some(Ask::Cancel) => return,
                Some(Ask::Finish) => {}
                None => std::future::pending().await,
            }
        }
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

async fn serve(listener: UnixListener, recording: Arc<AtomicBool>, asks: mpsc::Sender<Ask>) {
    while let Ok((mut stream, _)) = listener.accept().await {
        let mut word = String::new();
        let mut limited = (&mut stream).take(16);
        if tokio::time::timeout(Duration::from_secs(1), limited.read_to_string(&mut word)).await.is_err() {
            continue;
        }
        let answer = match word.as_str() {
            "cancel" => {
                let _ = asks.send(Ask::Cancel).await;
                "ok"
            }
            "finish" if recording.swap(false, Ordering::AcqRel) => {
                let _ = asks.send(Ask::Finish).await;
                "ok"
            }
            "finish" => "busy",
            _ => "",
        };
        let _ = stream.write_all(answer.as_bytes()).await;
    }
}

/// True while the shortcut is still held down. Every press counts, so holding it for long stays one press.
fn is_key_repeat(mark: &Path) -> bool {
    let last = std::fs::metadata(mark).and_then(|m| m.modified()).ok();
    let _ = std::fs::write(mark, "1");
    last.and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|since| since < KEY_REPEAT)
}

enum End {
    Finish,
    TimeUp,
    MicrophoneLost,
    Cancel,
}

pub async fn run(options: DictateOptions, context: Context) -> ExitCode {
    let started_by_shortcut = !std::io::stderr().is_terminal() && (options.toggle || options.copy || options.paste);
    let voice = Voice { popups: started_by_shortcut && !options.quiet };
    let folder = run_folder(&context);
    let _ = std::fs::create_dir_all(&folder);
    let socket = folder.join("qingyu-cli.sock");

    if options.toggle && is_key_repeat(&folder.join("qingyu-cli.pressed")) {
        return ExitCode::SUCCESS;
    }
    let mut desk = match Desk::open(socket.clone()).await {
        Ok(Some(desk)) => desk,
        Ok(None) if options.toggle => {
            if send(&socket, Ask::Finish).await == Some(Answer::Busy) {
                voice.say("上一段还在识别，请稍等");
            }
            return ExitCode::SUCCESS;
        }
        Ok(None) => {
            voice.say("已经在录音了。结束它：qingyu-cli dictate --stop");
            return ExitCode::FAILURE;
        }
        Err(problem) => {
            voice.say(&problem);
            return ExitCode::FAILURE;
        }
    };
    match dictation(&options, &context, &voice, &mut desk).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(Problem::Cancelled) => {
            eprintln!("已取消，没有识别");
            ExitCode::from(130)
        }
        Err(Problem::Failed(message)) => {
            if context.json {
                super::super::print_json(&json!({ "ok": false, "error": message }));
            }
            voice.say(&message);
            ExitCode::FAILURE
        }
    }
}

enum Problem {
    Cancelled,
    Failed(String),
}

impl From<String> for Problem {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

async fn dictation(options: &DictateOptions, context: &Context, voice: &Voice, desk: &mut Desk) -> Result<(), Problem> {
    let mut desktop = (options.copy || options.paste).then(|| Desktop::detect(options.terminal));
    if let Some(desktop) = &mut desktop {
        desktop.prepare(options.paste)?;
    }
    // Holding the socket means no other dictation owns a file in the folder.
    AudioRecorder::sweep_stale_temp_files();
    let recorder = Arc::new(AudioRecorder::new());
    let starting = Arc::clone(&recorder);
    tokio::task::spawn_blocking(move || starting.start(false)).await.map_err(|e| e.to_string())??;
    voice.say(match (options.toggle, std::io::stdin().is_terminal()) {
        (true, _) => "正在听，再按一次快捷键结束",
        (false, true) => "正在听，按回车结束，Ctrl+C 放弃",
        (false, false) => "正在听，用 qingyu-cli dictate --stop 结束",
    });

    // The word list and the connections are ready by the time the talking is over.
    let pipeline = Arc::new(context.pipeline());
    let warming = Arc::clone(&pipeline);
    tokio::spawn(async move { warming.preconnect("local.qingyu.cli", false).await });
    let settings = pipeline.store().lock().map(|s| s.settings.clone()).unwrap_or_default();
    if settings.asr_mode == ASREngineMode::LocalQwenHTTP && LocalQwenASRClient::is_xasr_address(&settings.local_qwen_url) {
        if let Some(path) = recorder.current_path() {
            // X-ASR reads along, so little is left to do at the end.
            let client = LocalQwenASRClient::new(settings.local_qwen_url, settings.asr_timeout_seconds, false);
            tokio::spawn(async move { client.start_xasr_stream(&path).await });
        }
    }

    let end = listen(options, &recorder, desk).await?;
    desk.recording.store(false, Ordering::Release);
    if matches!(end, End::Cancel) {
        recorder.cancel();
        return Err(Problem::Cancelled);
    }
    let stopping = Arc::clone(&recorder);
    let recorded = tokio::task::spawn_blocking(move || stopping.stop()).await.map_err(|e| e.to_string())??;
    let Some(recorded) = recorded else {
        return Err("录音太短，没有识别".to_owned().into());
    };
    match end {
        End::TimeUp => voice.say(&format!("录了 {} 秒，到了最长时间，正在识别", options.max_seconds)),
        End::MicrophoneLost => voice.say("麦克风断开了，正在识别已经录到的部分"),
        _ => {}
    }

    let mut request = TranscribeRequest::new(&recorded.path);
    request.audio_duration_ms = (recorded.duration_secs * 1000.0) as i64;
    request.active_app_name = "CLI".to_owned();
    request.active_bundle_id = "local.qingyu.cli".to_owned();
    request.scene_override = Some(context.scene);
    let session = tokio::select! {
        done = pipeline.transcribe_and_process(request) => done,
        () = given_up(desk) => {
            AudioRecorder::cleanup_file(&recorded.path);
            return Err(Problem::Cancelled);
        }
    };
    let session = match session {
        Ok(session) if session.edited_text.trim().is_empty() => return Err(nothing_heard(&recorded)),
        Ok(session) => session,
        Err(ASRError::EmptyTranscript) => return Err(nothing_heard(&recorded)),
        Err(problem) => {
            // Nobody should have to say it again because a service was not running.
            let kept = AudioRecorder::preserve_recording(&recorded.path);
            let retry = kept.map(|path| format!("\n录音还在，可以重试：qingyu-cli transcribe '{}'", path.display()));
            return Err(format!("{problem}{}", retry.unwrap_or_default()).into());
        }
    };
    AudioRecorder::cleanup_file(&recorded.path);

    let text = if options.terminal { one_line(&session.edited_text) } else { session.edited_text.clone() };
    if context.json {
        super::super::print_json(&super::super::session_to_json(&session));
    } else if desktop.is_none() || std::io::stdout().is_terminal() {
        println!("{text}");
    }
    if let Some(note) = &session.llm_status_note {
        voice.say(&format!("润色没有成功（{note}），用的是本机整理的文字"));
    }
    if let Some(desktop) = desktop {
        deliver(&desktop, &text, options.paste, voice)?;
    }
    Ok(())
}

fn deliver(desktop: &Desktop, text: &str, paste: bool, voice: &Voice) -> Result<(), Problem> {
    desktop.copy(text)?;
    if !paste {
        voice.say("已复制，可以粘贴了");
        return Ok(());
    }
    desktop
        .press_paste()
        .map_err(|reason| format!("没能自动粘贴（{reason}）。文字已经在剪贴板，请自己按粘贴键").into())
}

fn nothing_heard(recorded: &RecordedAudio) -> Problem {
    AudioRecorder::cleanup_file(&recorded.path);
    ASRError::EmptyTranscript.to_string().into()
}

async fn listen(options: &DictateOptions, recorder: &AudioRecorder, desk: &mut Desk) -> Result<End, String> {
    let mut enter = enter_key(!options.toggle && std::io::stdin().is_terminal());
    let mut time_up = std::pin::pin!(tokio::time::sleep(Duration::from_secs(options.max_seconds)));
    let mut check = tokio::time::interval(Duration::from_millis(200));
    let mut quit = Quit::new()?;
    loop {
        tokio::select! {
            Some(ask) = desk.asks.recv() => return Ok(if ask == Ask::Finish { End::Finish } else { End::Cancel }),
            Some(()) = enter.recv() => return Ok(End::Finish),
            () = &mut time_up => return Ok(End::TimeUp),
            () = quit.asked() => return Ok(End::Cancel),
            _ = check.tick() => if recorder.is_interrupted() { return Ok(End::MicrophoneLost) },
        }
    }
}

/// While the text is on its way: a cancel request or Ctrl+C.
async fn given_up(desk: &mut Desk) {
    match Quit::new() {
        Ok(mut quit) => tokio::select! { () = desk.cancelled() => {}, () = quit.asked() => {} },
        Err(_) => desk.cancelled().await,
    }
}

struct Quit([tokio::signal::unix::Signal; 3]);

impl Quit {
    fn new() -> Result<Self, String> {
        let on = |kind| signal(kind).map_err(|e| e.to_string());
        Ok(Self([on(SignalKind::interrupt())?, on(SignalKind::terminate())?, on(SignalKind::hangup())?]))
    }

    async fn asked(&mut self) {
        let [interrupt, terminate, hangup] = &mut self.0;
        tokio::select! { _ = interrupt.recv() => {}, _ = terminate.recv() => {}, _ = hangup.recv() => {} }
    }
}

/// A plain thread: a read from the terminal cannot be given up, and the runtime would wait for it.
fn enter_key(watch: bool) -> mpsc::Receiver<()> {
    let (tx, rx) = mpsc::channel(1);
    if watch {
        std::thread::spawn(move || {
            let mut line = String::new();
            if std::io::stdin().read_line(&mut line).is_ok_and(|read| read > 0) {
                let _ = tx.blocking_send(());
            }
        });
    }
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("qy-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn the_second_press_finishes_and_the_third_waits() {
        let dir = folder("toggle");
        let path = dir.join("s");
        assert_eq!(send(&path, Ask::Finish).await, None);
        let mut desk = Desk::open(path.clone()).await.unwrap().unwrap();
        assert!(Desk::open(path.clone()).await.unwrap().is_none(), "one dictation at a time");
        assert_eq!(send(&path, Ask::Finish).await, Some(Answer::Done));
        assert_eq!(desk.asks.recv().await, Some(Ask::Finish));
        assert_eq!(send(&path, Ask::Finish).await, Some(Answer::Busy));
        assert_eq!(send(&path, Ask::Cancel).await, Some(Answer::Done));
        tokio::time::timeout(Duration::from_secs(1), desk.cancelled()).await.unwrap();
        drop(desk);
        assert!(!path.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_killed_dictation_does_not_block_the_next_one() {
        let dir = folder("stale");
        let path = dir.join("s");
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        assert!(path.exists());
        assert!(Desk::open(path).await.unwrap().is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn holding_the_shortcut_is_one_press() {
        let dir = folder("held");
        let mark = dir.join("pressed");
        assert!(!is_key_repeat(&mark));
        assert!(is_key_repeat(&mark));
        assert!(is_key_repeat(&mark), "the repeats keep the mark fresh");
        let earlier = SystemTime::now() - Duration::from_secs(2);
        std::fs::File::options().write(true).open(&mark).unwrap().set_modified(earlier).unwrap();
        assert!(!is_key_repeat(&mark));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
