//! 运行时错误类型。`Display` 一律说人话，可直接展示给用户。

/// 运行时错误（sing-box 托管、提权 helper、配置生成）。
#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("找不到 sing-box 内核。请把 sing-box 放到应用同目录的 bin 文件夹，或设置 V2LITE_SINGBOX 环境变量后重试。")]
    SingBoxNotFound,
    #[error("sing-box 启动失败：{0}")]
    SingBoxStart(String),
    #[error("生成配置失败：{0}")]
    Config(String),
    #[error("未完成管理员授权，无法开启全局上网。请在系统弹窗中输入管理员密码。")]
    HelperNotElevated,
    #[error("后台服务未就绪，请退出并重新打开 v2lite。")]
    HelperNotReady,
    #[error("与后台服务通信失败：{0}")]
    Helper(String),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("操作失败：{0}")]
    Io(#[from] std::io::Error),
}

/// 配置存储错误（`Store`）。
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("找不到配置目录")]
    NoConfigDir,
    #[error("读写配置失败：{0}")]
    Io(#[from] std::io::Error),
}
