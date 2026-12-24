//! v2lite 运行时：sing-box 隧道托管 + 真 PING + 配置持久化。
//!
//! - [`tcp_ping`]：对节点服务器做 TCP 真连接延迟测试
//! - [`Store`]：分享链接与选中节点的持久化
//! - [`tunnel::TunnelManager`]：一个开关控制全局 TUN
//! - [`run_helper`]：`--elevated-helper` 提权后台进程入口

mod config;
mod error;
mod helper;
mod ping;
mod singbox;
mod store;
pub mod tunnel;

pub use error::{RuntimeError, StoreError};
pub use helper::run_helper;
pub use ping::{tcp_ping, PingOutcome};
pub use store::Store;
pub use tunnel::{TunnelManager, TunnelState};
