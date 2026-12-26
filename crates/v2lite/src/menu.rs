//! 应用命令：菜单栏和键盘共用同一条分发路径。

use gpui::{App, KeyBinding, Menu, MenuItem, PromptLevel, SystemMenuType, Window, actions};

use crate::import;

actions!(
    v2lite,
    [
        Toggle,
        OpenImport,
        Commit,
        CloseSheet,
        Next,
        Previous,
        Minimize,
        Close,
        Help,
        About,
        Hide,
        HideOthers,
        ShowAll,
        Quit,
        CheckUpdate
    ]
);

pub fn install(cx: &mut App) {
    let key = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    cx.bind_keys([
        KeyBinding::new("tab", Next, Some("App")),
        KeyBinding::new("shift-tab", Previous, Some("App")),
        KeyBinding::new("escape", CloseSheet, Some("App")),
        KeyBinding::new(&format!("{key}-enter"), Commit, Some("App")),
        KeyBinding::new(&format!("{key}-v"), import::Paste, Some("App")),
        KeyBinding::new(&format!("{key}-i"), OpenImport, Some("App")),
        KeyBinding::new(&format!("{key}-k"), Toggle, Some("App")),
        KeyBinding::new(&format!("{key}-w"), Close, None),
        KeyBinding::new("f1", Help, None),
    ]);
    cx.bind_keys(import::bindings());
    if !cfg!(target_os = "macos") {
        return;
    }
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.set_menus(vec![
        Menu {
            name: "v2lite".into(),
            items: vec![
                MenuItem::action("关于 v2lite", About),
                MenuItem::separator(),
                #[cfg(target_os = "macos")]
                MenuItem::action("检查更新…", CheckUpdate),
                #[cfg(target_os = "macos")]
                MenuItem::separator(),
                MenuItem::os_submenu("服务", SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action("隐藏 v2lite", Hide),
                MenuItem::action("隐藏其他应用", HideOthers),
                MenuItem::action("全部显示", ShowAll),
                MenuItem::separator(),
                MenuItem::action("退出 v2lite", Quit),
            ],
        },
        Menu {
            name: "连接".into(),
            items: vec![
                MenuItem::action("切换连接", Toggle),
                MenuItem::separator(),
                MenuItem::action("粘贴配置…", OpenImport),
            ],
        },
        Menu {
            name: "编辑".into(),
            items: vec![
                MenuItem::action("剪切", import::Cut),
                MenuItem::action("复制", import::Copy),
                MenuItem::action("粘贴", import::Paste),
                MenuItem::action("全选", import::SelectAll),
            ],
        },
        Menu {
            name: "窗口".into(),
            items: vec![
                MenuItem::action("最小化", Minimize),
                MenuItem::action("关闭窗口", Close),
            ],
        },
        Menu {
            name: "帮助".into(),
            items: vec![MenuItem::action("使用 v2lite", Help)],
        },
    ]);
}

pub fn about(_: &About, window: &mut Window, cx: &mut App) {
    let version = concat!("版本 ", env!("CARGO_PKG_VERSION"));
    drop(window.prompt(PromptLevel::Info, "v2lite", Some(version), &["好"], cx));
}

pub fn check_update(_: &CheckUpdate, window: &mut Window, cx: &mut App) {
    #[cfg(target_os = "macos")]
    crate::update::check_from_menu(window, cx);
    #[cfg(not(target_os = "macos"))]
    let _ = (window, cx);
}

pub fn help(_: &Help, window: &mut Window, cx: &mut App) {
    let instructions = "复制分享链接，点击「粘贴配置」导入。多条链接请分行粘贴。\n\n选择节点，点击开关。首次开启时，请按系统提示授权。连接后，所有流量都会通过所选节点。\n\n再次点击开关即可断开。";
    drop(window.prompt(
        PromptLevel::Info,
        "使用 v2lite",
        Some(instructions),
        &["好"],
        cx,
    ));
}
