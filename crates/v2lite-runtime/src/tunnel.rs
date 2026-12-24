//! 隧道托管：一个开关 = 全局 TUN 上网。
//!
//! `TunnelManager` 通过提权 helper（`--elevated-helper`）控制 sing-box：
//! 开 = 生成全局 TUN 配置并让 helper 启动；关 = 停掉 sing-box，系统复原。
//! stop 阶段不再需要管理员密码（helper 已是管理员身份）。

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use v2lite_link::Node;

use crate::config;
use crate::error::RuntimeError;
use crate::helper::{self, HelperClient};
use crate::singbox;
use crate::store;

const CONFIG_FILE: &str = "config.json";
const HELPER_WAIT: Duration = Duration::from_secs(60);

/// 隧道状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TunnelState {
    /// 已关闭，系统网络复原。
    Off,
    /// 正在开启（含等待管理员授权）。
    Starting,
    /// 全局 TUN 已生效。
    On,
    /// 出错了，附带一句人话原因。
    Failed(String),
}

/// 隧道管理器。一个实例对应产品里的那个开关。
pub struct TunnelManager {
    state: TunnelState,
}

impl Default for TunnelManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TunnelManager {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: TunnelState::Off,
        }
    }

    /// 开启全局 TUN。若已在跑则先停再换节点重启。
    ///
    /// 首次会弹系统授权框（提权一次），之后开关不再需要密码。
    ///
    /// # Errors
    /// sing-box 缺失、配置写入失败、未获管理员授权或 helper 报错时
    /// 返回 [`RuntimeError`]，`state()` 同步变为 [`TunnelState::Failed`]。
    pub fn start(&mut self, node: &Node) -> Result<(), RuntimeError> {
        self.state = TunnelState::Starting;
        match start_inner(node) {
            Ok(()) => {
                self.state = TunnelState::On;
                Ok(())
            }
            Err(e) => {
                self.state = TunnelState::Failed(e.to_string());
                Err(e)
            }
        }
    }

    /// 关闭全局 TUN，系统网络复原。不需要管理员密码。
    ///
    /// # Errors
    /// 仅当 helper 在跑且明确报错时返回 [`RuntimeError`]；
    /// helper 已退出视为隧道早已停掉，直接成功。
    pub fn stop(&mut self) -> Result<(), RuntimeError> {
        match stop_inner() {
            Ok(()) => {
                self.state = TunnelState::Off;
                Ok(())
            }
            Err(e) => {
                self.state = TunnelState::Failed(e.to_string());
                Err(e)
            }
        }
    }

    #[must_use]
    pub fn state(&self) -> TunnelState {
        self.state.clone()
    }
}

impl Drop for TunnelManager {
    /// 应用退出时让 helper 连同 sing-box 一起退出，系统彻底复原。
    fn drop(&mut self) {
        let _ = quit_helper();
    }
}

fn start_inner(node: &Node) -> Result<(), RuntimeError> {
    // 先确认 sing-box 在，避免白弹一次授权窗。
    singbox::find_singbox()?;

    let dir = store::config_dir()?;
    fs::create_dir_all(&dir)?;
    let config_path = dir.join(CONFIG_FILE);
    fs::write(&config_path, config::build_config(node)?)?;

    let mut client = ensure_helper(&dir)?;
    let response = client.start(&config_path)?;
    if response.ok {
        Ok(())
    } else {
        Err(RuntimeError::Helper(
            response.error.unwrap_or_else(|| "启动失败".to_string()),
        ))
    }
}

fn stop_inner() -> Result<(), RuntimeError> {
    let dir = store::config_dir()?;
    // helper 已退出 = 隧道早已停掉，无需动作，也无需密码。
    let Some(info) = helper::read_helper_info(&dir) else {
        return Ok(());
    };
    let Ok(mut client) = HelperClient::connect(&info) else {
        return Ok(());
    };
    let response = client.stop()?;
    if response.ok {
        Ok(())
    } else {
        Err(RuntimeError::Helper(
            response.error.unwrap_or_else(|| "关闭失败".to_string()),
        ))
    }
}

fn quit_helper() -> Result<(), RuntimeError> {
    let dir = store::config_dir()?;
    let Some(info) = helper::read_helper_info(&dir) else {
        return Ok(());
    };
    if let Ok(mut client) = HelperClient::connect(&info) {
        let _ = client.quit();
    }
    let _ = fs::remove_file(dir.join(helper::HELPER_FILE));
    Ok(())
}

/// 复用已在跑的 helper；否则提权拉起一个并等待就绪（等用户输密码）。
fn ensure_helper(dir: &Path) -> Result<HelperClient, RuntimeError> {
    if let Some(info) = helper::read_helper_info(dir)
        && let Ok(mut client) = HelperClient::connect(&info)
        && client.ping().unwrap_or(false)
    {
        return Ok(client);
    }

    let _ = fs::remove_file(dir.join(helper::HELPER_FILE));
    helper::spawn_elevated_helper(dir)?;

    let deadline = Instant::now() + HELPER_WAIT;
    loop {
        if let Some(info) = helper::read_helper_info(dir)
            && let Ok(mut client) = HelperClient::connect(&info)
            && client.ping().unwrap_or(false)
        {
            return Ok(client);
        }
        if Instant::now() >= deadline {
            return Err(RuntimeError::HelperNotElevated);
        }
        thread::sleep(Duration::from_millis(200));
    }
}
