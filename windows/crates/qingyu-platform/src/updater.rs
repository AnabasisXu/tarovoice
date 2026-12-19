use std::path::{Path, PathBuf};

/// Returns the installation directory if the running `QingYu.exe` is an NSIS-installed build
/// (matching `HKCU\Software\QingYuIME\InstallDir` or sitting beside `Uninstall.exe`), or `None`
/// for portable ZIP runs.
pub fn detect_windows_install_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().ok()?;
        let exe_dir = exe.parent()?.to_path_buf();
        if let Some(reg_dir) = crate::win_util::reg_read_string_hkcu(r"Software\QingYuIME", "InstallDir") {
            if paths_match_windows(&exe_dir.to_string_lossy(), &reg_dir) {
                return Some(exe_dir);
            }
        }
        if exe_dir.join("Uninstall.exe").is_file() {
            return Some(exe_dir);
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn current_process_id() -> u32 {
    std::process::id()
}

/// Spawns a detached helper script that waits for `parent_pid` to exit, executes the downloaded
/// NSIS installer silently into `install_dir`, relaunches `QingYu.exe` on exit code 0, and cleans
/// up the temporary download folder.
pub fn launch_windows_silent_installer(
    installer_path: &Path,
    install_dir: &Path,
    parent_pid: u32,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let installer_str = installer_path
            .to_str()
            .ok_or_else(|| "invalid installer path".to_string())?;
        let dir_str = install_dir
            .to_str()
            .ok_or_else(|| "invalid install directory".to_string())?
            .trim_end_matches(['\\', '/']);
        if installer_str.bytes().any(|b| matches!(b, 0 | b'\r' | b'\n'))
            || dir_str.bytes().any(|b| matches!(b, 0 | b'\r' | b'\n'))
        {
            return Err("path contains unsupported control characters".to_string());
        }
        let work_dir = installer_path
            .parent()
            .ok_or_else(|| "missing temp directory".to_string())?;
        let script_path = work_dir.join("apply-update.ps1");
        let script = "\u{FEFF}param([int]$ParentPid, [string]$Installer, [string]$InstallDir)\r\n\
$deadline = (Get-Date).AddSeconds(30)\r\n\
$parentExited = $false\r\n\
while ((Get-Date) -lt $deadline) {\r\n\
    if (-not (Get-Process -Id $ParentPid -ErrorAction SilentlyContinue)) {\r\n\
        $parentExited = $true\r\n\
        break\r\n\
    }\r\n\
    Start-Sleep -Milliseconds 200\r\n\
}\r\n\
if ($parentExited) {\r\n\
    Start-Sleep -Milliseconds 300\r\n\
    $proc = $null\r\n\
    try {\r\n\
        $proc = Start-Process -FilePath $Installer -ArgumentList (\"/S /D=\" + $InstallDir) -Wait -PassThru -WindowStyle Hidden\r\n\
    } catch {\r\n\
        $proc = $null\r\n\
    }\r\n\
    $exe = Join-Path $InstallDir \"QingYu.exe\"\r\n\
    if (Test-Path -LiteralPath $exe) {\r\n\
        if ($proc -and $proc.ExitCode -eq 0) {\r\n\
            Start-Process -FilePath $exe -WorkingDirectory $InstallDir\r\n\
        } else {\r\n\
            Start-Process -FilePath $exe -ArgumentList \"--update-failed\" -WorkingDirectory $InstallDir\r\n\
        }\r\n\
    }\r\n\
}\r\n\
Start-Sleep -Seconds 2\r\n\
$work = Split-Path -Parent $Installer\r\n\
Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue\r\n";
        std::fs::write(&script_path, script.as_bytes()).map_err(|e| e.to_string())?;

        let ps_exe = std::env::var_os("SystemRoot")
            .map(|root| {
                PathBuf::from(root)
                    .join("System32")
                    .join("WindowsPowerShell")
                    .join("v1.0")
                    .join("powershell.exe")
            })
            .filter(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from("powershell.exe"));

        Command::new(ps_exe)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
            ])
            .arg(&script_path)
            .arg("-ParentPid")
            .arg(parent_pid.to_string())
            .arg("-Installer")
            .arg(installer_str)
            .arg("-InstallDir")
            .arg(dir_str)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (installer_path, install_dir, parent_pid);
        Err("Windows installer is only supported on Windows".to_string())
    }
}

#[allow(dead_code)]
fn normalize_windows_dir(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    let no_prefix = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);
    no_prefix
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

#[allow(dead_code)]
fn paths_match_windows(a: &str, b: &str) -> bool {
    let na = normalize_windows_dir(a);
    let nb = normalize_windows_dir(b);
    !na.is_empty() && na == nb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_install_dir_comparison_normalizes_slashes_case_and_prefix() {
        assert!(paths_match_windows(
            r"\\?\C:\Users\Alice\AppData\Local\QingYuIME\",
            r"c:/users/alice/appdata/local/qingyuime"
        ));
        assert!(!paths_match_windows(
            r"C:\Downloads\QingYu-portable",
            r"C:\Users\Alice\AppData\Local\QingYuIME"
        ));
        assert!(!paths_match_windows("", ""));
    }
}
