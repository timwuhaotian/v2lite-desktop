//! 定位 sing-box 可执行文件。
//!
//! 顺序：环境变量 `V2LITE_SINGBOX` → 可执行文件同目录 `bin/sing-box(.exe)`
//! → 安装包内核目录 → `~/.v2lite/bin/` → `PATH`。

use std::fs::File;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::error::RuntimeError;

const EXE_NAME: &str = if cfg!(windows) { "sing-box.exe" } else { "sing-box" };
const ERR_LOG: &str = "sing-box-err.log";

/// 按约定顺序查找 sing-box 可执行文件；找不到时用人话说清。
pub(crate) fn find_singbox() -> Result<PathBuf, RuntimeError> {
    if let Some(path) = std::env::var_os("V2LITE_SINGBOX") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let candidate = dir.join("bin").join(EXE_NAME);
        if candidate.is_file() {
            return Ok(candidate);
        }
        #[cfg(target_os = "macos")]
        if dir.ends_with("Contents/MacOS") {
            let bundled = dir.join("../Resources/bin").join(EXE_NAME);
            if bundled.is_file() {
                return Ok(bundled);
            }
        }
        #[cfg(windows)]
        if dir.join(EXE_NAME).is_file() {
            return Ok(dir.join(EXE_NAME));
        }
    }

    if let Some(home) = home_dir() {
        let candidate = home.join(".v2lite").join("bin").join(EXE_NAME);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(EXE_NAME);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    Err(RuntimeError::SingBoxNotFound)
}

/// 以 `sing-box run -c <config_path>` 拉起内核。启动即退出视为失败，
/// 并把错误日志尾部带进错误信息（出错说人话）。
pub(crate) fn spawn_singbox(config_dir: &std::path::Path, config_path: &str) -> Result<Child, RuntimeError> {
    let exe = find_singbox()?;
    let err_log = config_dir.join(ERR_LOG);
    let stderr_file = File::create(&err_log)
        .map_err(|e| RuntimeError::SingBoxStart(format!("无法创建错误日志：{e}")))?;
    let stderr = stderr_file
        .try_clone()
        .map_err(|e| RuntimeError::SingBoxStart(format!("无法准备错误日志：{e}")))?;

    let mut child = Command::new(exe)
        .arg("run")
        .arg("-c")
        .arg(config_path)
        .stdout(Stdio::null())
        .stderr(Stdio::from(stderr))
        .spawn()
        .map_err(|e| RuntimeError::SingBoxStart(format!("无法启动：{e}")))?;

    std::thread::sleep(Duration::from_millis(400));
    match child.try_wait() {
        Ok(Some(_status)) => Err(RuntimeError::SingBoxStart(format!(
            "请检查配置。{}",
            crate::helper::tail_error_log(&err_log)
        ))),
        Ok(None) => Ok(child),
        Err(e) => Err(RuntimeError::SingBoxStart(format!("无法确认运行状态：{e}"))),
    }
}

fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Some(home) = std::env::var_os("USERPROFILE") {
        return Some(PathBuf::from(home));
    }
    #[cfg(not(windows))]
    if let Some(home) = std::env::var_os("HOME") {
        return Some(PathBuf::from(home));
    }
    None
}
