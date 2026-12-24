//! 液态玻璃设计令牌：环境色场、玻璃面、墨色与状态色。

use gpui::{Hsla, SharedString, rgba};

/// 系统 UI 字体，macOS 与 Windows 各用各家。
pub fn font() -> SharedString {
    if cfg!(target_os = "macos") {
        "SF Pro Text".into()
    } else if cfg!(target_os = "windows") {
        "Segoe UI Variable Text".into()
    } else {
        "Inter".into()
    }
}

/// 玻璃面板填充。
pub fn glass() -> Hsla {
    rgba(0xFFFF_FFA3).into()
}

/// 导入面板的实玻璃：盖住底层内容。
pub fn sheet() -> Hsla {
    rgba(0xF2F5_FBFF).into()
}

/// 强化的玻璃：英雄控件与按钮。
pub fn glass_strong() -> Hsla {
    rgba(0xFFFF_FFC7).into()
}

/// 玻璃内缘亮线。
pub fn edge_light() -> Hsla {
    rgba(0xFFFF_FFE0).into()
}

/// 玻璃内缘暗线。
pub fn edge_dark() -> Hsla {
    rgba(0x1B22_3012).into()
}

/// 主文字。
pub fn ink() -> Hsla {
    rgba(0x1B22_30FF).into()
}

/// 次级文字。
pub fn ink_soft() -> Hsla {
    rgba(0x454E_63FF).into()
}

/// 弱化文字与占位符。
pub fn ink_faint() -> Hsla {
    rgba(0x5564_7BFF).into()
}

/// 粘贴快捷键按平台。
pub fn paste_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘V"
    } else {
        "Ctrl+V"
    }
}

/// 品牌强调色（液态紫蓝）。
pub fn accent() -> Hsla {
    rgba(0x4B4E_E7FF).into()
}

/// 已连接的液态青绿。
pub fn live() -> Hsla {
    rgba(0x12A9_8CFF).into()
}

/// 已连接状态的文字色。
pub fn live_text() -> Hsla {
    rgba(0x0A7A_62FF).into()
}

/// 连接中的琥珀光。
pub fn amber() -> Hsla {
    rgba(0xD69A_2EFF).into()
}

/// 连接中状态的文字色。
pub fn amber_text() -> Hsla {
    rgba(0x8A5E_10FF).into()
}

/// 错误光。
pub fn danger() -> Hsla {
    rgba(0xD144_3EFF).into()
}

/// 错误文字。
pub fn danger_text() -> Hsla {
    rgba(0xB22B_22FF).into()
}

/// 环境色场一：暮紫。
pub fn field_violet() -> Hsla {
    rgba(0x6D5B_F20F).into()
}

/// 环境色场二：海青。
pub fn field_teal() -> Hsla {
    rgba(0x2FB8_A80D).into()
}

/// 环境色场三：暖杏。
pub fn field_apricot() -> Hsla {
    rgba(0xF2A4_5B0C).into()
}

/// 环境色场四：白昼光。
pub fn field_day() -> Hsla {
    rgba(0xF3F6_FC4D).into()
}
