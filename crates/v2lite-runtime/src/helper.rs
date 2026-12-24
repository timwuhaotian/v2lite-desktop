//! `--elevated-helper`：以管理员身份运行一次的后台进程。
//!
//! 持有 sing-box 子进程，监听 127.0.0.1 上的 JSON-lines 控制端口；
//! 端口 + 随机 token 写入配置目录 `helper.json`，每次请求校验 token。
//! 协议：`{"cmd":"start","config_path":...}` / `stop` / `quit` / `ping`（探活）。

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;

use crate::error::RuntimeError;
use crate::singbox;
use crate::store;

pub(crate) const HELPER_FILE: &str = "helper.json";

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Request {
    cmd: String,
    token: String,
    #[serde(default)]
    config_path: Option<String>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Response {
    pub(crate) ok: bool,
    #[serde(default)]
    pub(crate) error: Option<String>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct HelperInfo {
    pub(crate) port: u16,
    pub(crate) token: String,
    #[allow(dead_code)]
    pub(crate) pid: u32,
}

impl Response {
    fn ok() -> Self {
        Self { ok: true, error: None }
    }

    fn fail(reason: impl Into<String>) -> Self {
        Self { ok: false, error: Some(reason.into()) }
    }
}

/// `--elevated-helper` 模式入口：常驻服务，直到收到 `quit`。
///
/// # Errors
/// 配置目录不可用、端口监听或服务信息写入失败时返回 [`RuntimeError`]。
pub fn run_helper() -> Result<(), RuntimeError> {
    let dir = resolve_helper_dir()?;
    fs::create_dir_all(&dir)?;

    let token = generate_token();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();

    let info = HelperInfo { port, token: token.clone(), pid: std::process::id() };
    let info_path = dir.join(HELPER_FILE);
    write_helper_info(&info_path, &info)?;

    let mut child: Option<Child> = None;
    serve(&listener, &token, &dir, &mut child);

    stop_child(&mut child);
    let _ = fs::remove_file(&info_path);
    Ok(())
}

fn serve(listener: &TcpListener, token: &str, dir: &Path, child: &mut Option<Child>) {
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(e) => {
                log::warn!("接受控制连接失败：{e}");
                continue;
            }
        };
        if handle_connection(stream, token, dir, child) {
            break;
        }
    }
}

/// 返回 `true` 表示收到 quit，服务应退出。
fn handle_connection(mut stream: TcpStream, token: &str, dir: &Path, child: &mut Option<Child>) -> bool {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let mut line = String::new();
    match BufReader::new(&stream).read_line(&mut line) {
        Ok(0) | Err(_) => return false,
        Ok(_) => {}
    }

    let mut quit = false;
    let response = match serde_json::from_str::<Request>(line.trim()) {
        Err(_) => Response::fail("请求格式错误"),
        Ok(req) if req.token != token => Response::fail("令牌校验失败"),
        Ok(req) => {
            let response = dispatch(&req, dir, child);
            quit = req.cmd == "quit" && response.ok;
            response
        }
    };

    if let Ok(mut text) = serde_json::to_string(&response) {
        text.push('\n');
        let _ = stream.write_all(text.as_bytes());
    }
    quit
}

fn dispatch(req: &Request, dir: &Path, child: &mut Option<Child>) -> Response {
    match req.cmd.as_str() {
        "ping" => Response::ok(),
        "start" => match req.config_path.as_deref() {
            None => Response::fail("缺少配置路径"),
            Some(config_path) => {
                stop_child(child); // 已在跑则先停，换节点重启
                match singbox::spawn_singbox(dir, config_path) {
                    Ok(new_child) => {
                        *child = Some(new_child);
                        Response::ok()
                    }
                    Err(e) => Response::fail(e.to_string()),
                }
            }
        },
        "stop" | "quit" => {
            stop_child(child);
            Response::ok()
        }
        _ => Response::fail("未知命令"),
    }
}

fn stop_child(child: &mut Option<Child>) {
    if let Some(mut running) = child.take() {
        let _ = running.kill();
        let _ = running.wait();
    }
}

fn resolve_helper_dir() -> Result<PathBuf, RuntimeError> {
    let args: Vec<String> = std::env::args().collect();
    let explicit = args
        .iter()
        .position(|arg| arg == "--config-dir")
        .and_then(|index| args.get(index + 1));
    match explicit {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => Ok(store::config_dir()?),
    }
}

fn write_helper_info(path: &Path, info: &HelperInfo) -> Result<(), RuntimeError> {
    let text = serde_json::to_string(info).map_err(|e| RuntimeError::Helper(format!("写服务信息失败：{e}")))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub(crate) fn read_helper_info(dir: &Path) -> Option<HelperInfo> {
    let text = fs::read_to_string(dir.join(HELPER_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// 128 位随机 token（RandomState 每次实例化都取自系统熵源）。
fn generate_token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut hasher_a = RandomState::new().build_hasher();
    let mut hasher_b = RandomState::new().build_hasher();
    hasher_a.write_u64(u64::try_from(nanos).unwrap_or(0));
    hasher_b.write_u64(u64::try_from(nanos.rotate_left(32)).unwrap_or(0));
    format!("{:016x}{:016x}", hasher_a.finish(), hasher_b.finish())
}

/// 以管理员身份拉起本二进制的 `--elevated-helper`。
///
/// macOS 用 osascript 弹系统授权框（用户输一次密码）；
/// Windows 用 powershell `Start-Process -Verb RunAs`（UAC）。
/// 注意：Windows 分支在本机（macOS）上无法编译验证，仅人工核对。
pub(crate) fn spawn_elevated_helper(dir: &Path) -> Result<(), RuntimeError> {
    let exe = std::env::current_exe()
        .map_err(|e| RuntimeError::Helper(format!("找不到应用可执行文件：{e}")))?;
    spawn_elevated(&exe, dir)
}

#[cfg(target_os = "macos")]
fn spawn_elevated(exe: &Path, dir: &Path) -> Result<(), RuntimeError> {
    let inner = format!(
        "trap '' HUP; {} --elevated-helper --config-dir {} </dev/null >/dev/null 2>&1 &",
        sh_quote(&exe.display().to_string()),
        sh_quote(&dir.display().to_string()),
    );
    let script = format!(
        "do shell script \"{}\" with administrator privileges",
        applescript_quote(&inner),
    );
    let status = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script)
        .status()
        .map_err(|e| RuntimeError::Helper(format!("无法发起管理员授权：{e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(RuntimeError::HelperNotElevated)
    }
}

#[cfg(windows)]
fn spawn_elevated(exe: &Path, dir: &Path) -> Result<(), RuntimeError> {
    // 未验证：Windows 分支在 macOS 上不参与编译，无法 cargo check。
    let script = format!(
        "Start-Process -FilePath '{}' -ArgumentList '--elevated-helper','--config-dir','{}' -Verb RunAs",
        ps_single_quote(&exe.display().to_string()),
        ps_single_quote(&dir.display().to_string()),
    );
    let status = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .map_err(|e| RuntimeError::Helper(format!("无法发起管理员授权：{e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(RuntimeError::HelperNotElevated)
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn spawn_elevated(_exe: &Path, _dir: &Path) -> Result<(), RuntimeError> {
    Err(RuntimeError::Helper("此系统暂不支持自动提权".to_string()))
}

/// 单引号包裹的 POSIX sh 引用。
fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// `AppleScript` 字符串引用（外层是双引号字符串）。
fn applescript_quote(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// PowerShell 单引号字符串引用。
#[allow(dead_code)]
fn ps_single_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// 应用侧 helper 客户端：连接 127.0.0.1 控制端口并逐请求校验 token。
pub(crate) struct HelperClient {
    stream: TcpStream,
    token: String,
}

impl HelperClient {
    pub(crate) fn connect(info: &HelperInfo) -> std::io::Result<Self> {
        let address = (Ipv4Addr::LOCALHOST, info.port).into();
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(1))?;
        stream.set_read_timeout(Some(Duration::from_secs(15)))?;
        stream.set_write_timeout(Some(Duration::from_secs(15)))?;
        Ok(Self { stream, token: info.token.clone() })
    }

    pub(crate) fn ready(dir: &Path) -> Option<Self> {
        let info = read_helper_info(dir)?;
        let probe = Self::connect(&info).ok()?;
        probe.stream.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
        let response = probe.request("ping", None).ok()?;
        if !response.ok {
            return None;
        }
        Self::connect(&info).ok()
    }

    pub(crate) fn start(self, config_path: &Path) -> Result<Response, RuntimeError> {
        self.request("start", Some(&config_path.display().to_string()))
    }

    pub(crate) fn stop(self) -> Result<Response, RuntimeError> {
        self.request("stop", None)
    }

    pub(crate) fn quit(self) -> Result<Response, RuntimeError> {
        self.request("quit", None)
    }

    fn request(mut self, cmd: &str, config_path: Option<&str>) -> Result<Response, RuntimeError> {
        let request = Request {
            cmd: cmd.to_string(),
            token: self.token,
            config_path: config_path.map(str::to_string),
        };
        let mut line = serde_json::to_string(&request)
            .map_err(|e| RuntimeError::Helper(format!("请求序列化失败：{e}")))?;
        line.push('\n');

        self.stream
            .write_all(line.as_bytes())
            .map_err(|e| RuntimeError::Helper(format!("无法连接后台服务：{e}")))?;

        let mut reply = String::new();
        BufReader::new(&self.stream)
            .read_line(&mut reply)
            .map_err(|e| RuntimeError::Helper(format!("后台服务响应失败：{e}")))?;
        serde_json::from_str(reply.trim())
            .map_err(|_| RuntimeError::Helper("后台服务响应异常".to_string()))
    }
}

/// 读 sing-box 错误日志尾部（启动即退出时给用户一句可排查的话）。
pub(crate) fn tail_error_log(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    let text = text.trim();
    if text.is_empty() {
        return "未提供错误详情，请检查配置".to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let start = chars.len().saturating_sub(300);
    chars[start..].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_client_can_send_a_command_after_ping() -> Result<(), RuntimeError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let info = HelperInfo {
            port: listener.local_addr()?.port(),
            token: generate_token(),
            pid: std::process::id(),
        };
        let dir = std::env::temp_dir().join(format!("v2lite-helper-{}-{}", info.pid, info.port));
        fs::create_dir(&dir)?;
        write_helper_info(&dir.join(HELPER_FILE), &info)?;
        let server_dir = dir.clone();
        let server = std::thread::spawn(move || {
            serve(&listener, &info.token, &server_dir, &mut None);
        });
        let client = HelperClient::ready(&dir).ok_or(RuntimeError::HelperNotReady)?;
        assert!(client.quit()?.ok);
        assert!(server.join().is_ok());
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
