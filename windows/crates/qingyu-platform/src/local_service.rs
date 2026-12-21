use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use qingyu_core::LocalASRInstallation;

use crate::quote_windows_arg;

const WORKER_SCRIPT_NAME: &str = "qingyu_local_win.py";
const PID_FILE_NAME: &str = "agent.pid";

#[cfg(windows)]
const LOCAL_ASR_AUTOSTART_VALUE: &str = "QingYuLocalASR";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalServiceStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub autostart_enabled: bool,
    pub worker_script: Option<PathBuf>,
}

pub struct LocalServiceController;

fn local_asr_dir() -> PathBuf {
    LocalASRInstallation::default_roots()
        .0
        .unwrap_or_else(std::env::temp_dir)
        .join("QingYuIME")
        .join("LocalASR")
}

fn pid_file_path() -> PathBuf {
    local_asr_dir().join(PID_FILE_NAME)
}

fn extracted_worker_path() -> PathBuf {
    local_asr_dir().join(WORKER_SCRIPT_NAME)
}

fn read_pid_file(path: &Path) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse::<u32>().ok().filter(|&p| p > 0)
}

fn write_file_atomically(target: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| qingyu_core::ui_text_fmt("无法创建目录：{0}", &[&e.to_string()]))?;
    }
    let tmp = target.with_extension(format!("tmp-{}", uuid::Uuid::new_v4()));
    fs::write(&tmp, bytes).map_err(|e| qingyu_core::ui_text_fmt("写入临时文件失败：{0}", &[&e.to_string()]))?;
    match fs::rename(&tmp, target) {
        Ok(()) => Ok(()),
        Err(first_err) => {
            if target.exists() {
                let _ = fs::remove_file(target);
                fs::rename(&tmp, target).map_err(|e| {
                    let _ = fs::remove_file(&tmp);
                    qingyu_core::ui_text_fmt("替换文件失败：{0}", &[&e.to_string()])
                })
            } else {
                let _ = fs::remove_file(&tmp);
                Err(qingyu_core::ui_text_fmt("保存文件失败：{0}", &[&first_err.to_string()]))
            }
        }
    }
}

fn extract_worker_to(target: &Path, embedded_bytes: &[u8]) -> Result<PathBuf, String> {
    if embedded_bytes.is_empty() {
        return Err(qingyu_core::ui_text("内置本机服务脚本为空"));
    }
    if fs::read(target).ok().as_deref() == Some(embedded_bytes) {
        return Ok(target.to_path_buf());
    }
    write_file_atomically(target, embedded_bytes)?;
    Ok(target.to_path_buf())
}

#[allow(dead_code)]
fn format_autostart_command(
    python_exe: &Path,
    worker_script: &Path,
    model_dir: &Path,
) -> Result<String, String> {
    // Prefer windowless pythonw.exe when available so logon autostart shows no console window.
    let effective_py = prefer_pythonw(python_exe);
    let a = quote_windows_arg(&effective_py.to_string_lossy())?;
    let b = quote_windows_arg(&worker_script.to_string_lossy())?;
    let c = quote_windows_arg(&model_dir.to_string_lossy())?;
    Ok(format!("{a} {b} {c}"))
}

#[allow(dead_code)]
fn prefer_pythonw(python_exe: &Path) -> PathBuf {
    let is_python_exe = python_exe
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("python.exe"));
    if is_python_exe {
        let candidate = python_exe.with_file_name("pythonw.exe");
        if candidate.is_file() {
            return candidate;
        }
    }
    python_exe.to_path_buf()
}

#[cfg(windows)]
fn is_python_worker_alive(pid: u32) -> bool {
    crate::win_util::process_exe_basename_if_alive(pid).is_some()
        && crate::win_util::open_process_query_limited(pid).is_ok_and(|handle| is_our_worker(handle.0))
}

/// Windows reuses process IDs. The worker writes the file after it started, so any process younger
/// than the file is someone else's Python.
#[cfg(windows)]
fn is_our_worker(process: windows::Win32::Foundation::HANDLE) -> bool {
    use std::os::windows::fs::MetadataExt;
    let is_python = crate::win_util::query_process_exe_basename(process)
        .is_some_and(|b| b == "python.exe" || b == "pythonw.exe");
    let written = fs::metadata(pid_file_path()).map(|m| m.last_write_time()).ok();
    let created = crate::win_util::process_creation_time(process);
    is_python && matches!((created, written), (Some(created), Some(written)) if created <= written)
}

#[cfg(not(windows))]
fn is_python_worker_alive(_pid: u32) -> bool {
    false
}

impl LocalServiceController {
    pub fn status() -> LocalServiceStatus {
        let pid_opt = read_pid_file(&pid_file_path());
        let (running, pid) = match pid_opt {
            Some(p) if is_python_worker_alive(p) => (true, Some(p)),
            _ => (false, None),
        };
        LocalServiceStatus {
            running,
            pid,
            autostart_enabled: Self::is_autostart_enabled(),
            worker_script: Self::find_worker_script(),
        }
    }

    pub fn find_worker_script() -> Option<PathBuf> {
        let mut candidates = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join(WORKER_SCRIPT_NAME));
                candidates.push(dir.join("assets").join(WORKER_SCRIPT_NAME));
            }
        }
        candidates.push(extracted_worker_path());
        candidates.into_iter().find(|p| p.is_file())
    }

    pub fn ensure_worker_script_extracted(embedded_bytes: &[u8]) -> Result<PathBuf, String> {
        extract_worker_to(&extracted_worker_path(), embedded_bytes)
    }

    pub fn start(
        python_exe: &Path,
        model_dir: &Path,
        worker_script: &Path,
    ) -> Result<u32, String> {
        if !python_exe.is_file() {
            return Err(qingyu_core::ui_text("未找到有效的 Python 可执行文件"));
        }
        if !worker_script.is_file() {
            return Err(qingyu_core::ui_text("未找到本机语音服务脚本 qingyu_local_win.py"));
        }
        if !model_dir.is_dir() {
            return Err(qingyu_core::ui_text("未找到有效的本机模型目录"));
        }
        let current = Self::status();
        if current.running {
            if let Some(pid) = current.pid {
                return Ok(pid);
            }
        }

        let mut cmd = Command::new(python_exe);
        cmd.arg(worker_script)
            .arg(model_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let pid_file = pid_file_path();
        let previous = read_pid_file(&pid_file);
        let mut child = cmd
            .spawn()
            .map_err(|e| qingyu_core::ui_text_fmt("无法启动本机语音服务：{0}", &[&e.to_string()]))?;
        // The venv launcher can have a different PID from the server. Only the
        // worker that actually binds 18412 publishes its PID, including at logon.
        // This runs on the blocking pool; never wait here for model loading.
        let started = std::time::Instant::now();
        loop {
            if let Some(exit) = child.try_wait()
                .map_err(|e| qingyu_core::ui_text_fmt("无法启动本机语音服务：{0}", &[&e.to_string()]))?
            {
                return Err(qingyu_core::ui_text_fmt("无法启动本机语音服务：{0}", &[&exit.to_string()]));
            }
            if let Some(pid) = read_pid_file(&pid_file) {
                if Some(pid) != previous || pid == child.id() {
                    return Ok(pid);
                }
            }
            if started.elapsed() >= std::time::Duration::from_secs(2) {
                // Slow Python startup or locked marker. Continue checking HTTP
                // health in the app; never overwrite another listener's PID.
                return Ok(child.id());
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }

    pub fn stop() -> Result<(), String> {
        let pid_path = pid_file_path();
        let pid_opt = read_pid_file(&pid_path);

        #[cfg(windows)]
        {
            if let Some(pid) = pid_opt {
                use windows::Win32::System::Threading::{
                    OpenProcess, TerminateProcess, WaitForSingleObject,
                    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
                };
                if let Ok(handle) = unsafe {
                    OpenProcess(
                        PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                        false,
                        pid,
                    )
                } {
                    let guard = crate::win_util::OwnedHandle(handle);
                    if is_our_worker(guard.0) {
                        unsafe {
                            let _ = TerminateProcess(guard.0, 0);
                            let _ = WaitForSingleObject(guard.0, 2000);
                        }
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = pid_opt;
        }
        let _ = fs::remove_file(&pid_path);
        Ok(())
    }

    pub fn set_autostart(
        enabled: bool,
        python_exe: Option<&Path>,
        model_dir: Option<&Path>,
        worker_script: Option<&Path>,
    ) -> Result<(), String> {
        #[cfg(windows)]
        {
            use crate::win_util::{reg_delete_value_hkcu, reg_write_string_hkcu, HKCU_RUN_SUBKEY};
            if enabled {
                let py = python_exe.ok_or_else(|| qingyu_core::ui_text("缺少 Python 路径"))?;
                let model = model_dir.ok_or_else(|| qingyu_core::ui_text("缺少模型目录路径"))?;
                let worker = worker_script.ok_or_else(|| qingyu_core::ui_text("缺少服务脚本路径"))?;
                let cmd = format_autostart_command(py, worker, model)?;
                reg_write_string_hkcu(HKCU_RUN_SUBKEY, LOCAL_ASR_AUTOSTART_VALUE, &cmd)
            } else {
                reg_delete_value_hkcu(HKCU_RUN_SUBKEY, LOCAL_ASR_AUTOSTART_VALUE)
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (enabled, python_exe, model_dir, worker_script);
            Err("本机服务开机自启仅在 Windows 上支持".to_string())
        }
    }

    pub fn is_autostart_enabled() -> bool {
        #[cfg(windows)]
        {
            crate::win_util::reg_read_string_hkcu(
                crate::win_util::HKCU_RUN_SUBKEY,
                LOCAL_ASR_AUTOSTART_VALUE,
            )
            .is_some_and(|v| !v.trim().is_empty())
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_worker_writes_and_is_idempotent() {
        let dir = std::env::temp_dir().join(format!("qingyu-svc-test-{}", uuid::Uuid::new_v4()));
        let target = dir.join("qingyu_local_win.py");
        let bytes = b"# worker v1\n";
        let out = extract_worker_to(&target, bytes).unwrap();
        assert_eq!(out, target);
        assert_eq!(fs::read(&target).unwrap(), bytes);
        // Same content succeeds without error; updated content overwrites.
        extract_worker_to(&target, bytes).unwrap();
        extract_worker_to(&target, b"# worker v2\n").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"# worker v2\n");
        assert!(extract_worker_to(&target, b"").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn autostart_command_quotes_all_paths_and_prefers_pythonw() {
        let dir = std::env::temp_dir().join(format!("qingyu-py-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let py = dir.join("python.exe");
        let pyw = dir.join("pythonw.exe");
        let worker = dir.join("qingyu_local_win.py");
        let model = dir.join("my model");
        fs::write(&py, b"").unwrap();
        let cmd1 = format_autostart_command(&py, &worker, &model).unwrap();
        assert!(cmd1.contains("python.exe\""));
        assert!(cmd1.contains("my model\""));

        fs::write(&pyw, b"").unwrap();
        let cmd2 = format_autostart_command(&py, &worker, &model).unwrap();
        assert!(cmd2.contains("pythonw.exe\""));
        let _ = fs::remove_dir_all(&dir);
    }
}
