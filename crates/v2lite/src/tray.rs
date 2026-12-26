//! macOS 菜单栏（状态栏）图标：默认节点快速切换 + 检查更新。
//!
//! 菜单动作不直接回呼 gpui，而是发进 channel（[`attach`] 注入的发送端），
//! 由 [`crate::app::AppView`] 的任务收一条处理一条，避免菜单跟踪期间重入
//! gpui 主循环。菜单只在状态变化时重建，图标内容随之推送一次。

#![allow(unsafe_code)]
#![allow(unexpected_cfgs)] // objc 0.2 的宏带 `cargo-clippy` cfg 探测。

use std::cell::{Cell, RefCell};
use std::ffi::{CString, c_void};
use std::ptr;
use std::sync::{Mutex, OnceLock};

use cocoa::foundation::NSSize;
use futures::channel::mpsc::UnboundedSender;
use objc::declare::ClassDecl;
use objc::runtime::{Class, NO, Object, Sel, YES};
use objc::{class, msg_send, sel, sel_impl};

/// 菜单动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayMsg {
    /// 开/关连接。
    Toggle,
    /// 把第 n 个节点设为默认（并按当前状态重连）。
    Select(usize),
    /// 检查更新。
    CheckUpdate,
    /// 显示主窗口。
    Show,
    /// 退出应用。
    Quit,
    /// 菜单刚关闭，补一次状态同步（菜单打开期间跳过的重建在这里补上）。
    Resync,
}

/// 菜单要展示的状态快照。
pub struct TrayModel {
    pub names: Vec<String>,
    pub selected: usize,
    pub toggle_label: String,
    pub toggle_enabled: bool,
}

const TAG_TOGGLE: isize = 0;
const TAG_CHECK: isize = 1;
const TAG_SHOW: isize = 2;
const TAG_QUIT: isize = 3;
const TAG_NODE: isize = 1000;

/// 菜单栏图标用主窗口那颗品牌标（与界面里的 logo 同一张图）。
const BRAND_PNG: &[u8] = include_bytes!("../../../resources/brand.png");
/// 菜单栏图标边长（点）。
const ICON_SIZE: f64 = 20.;

static SENDER: Mutex<Option<UnboundedSender<TrayMsg>>> = Mutex::new(None);

thread_local! {
    static ITEM: RefCell<Option<TrayItem>> = const { RefCell::new(None) };
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
}

struct TrayItem {
    status_item: *mut Object,
    target: *mut Object,
    /// 持有（retain）的图标。
    image: *mut Object,
    signature: String,
}

/// 注入菜单动作的接收端。重复调用覆盖旧的。
pub fn attach(sender: UnboundedSender<TrayMsg>) {
    if let Ok(mut slot) = SENDER.lock() {
        *slot = Some(sender);
    }
}

fn push(msg: TrayMsg) {
    let sender = SENDER.lock().ok().and_then(|slot| slot.clone());
    if let Some(sender) = sender {
        let _ = sender.unbounded_send(msg);
    }
}

/// 建菜单栏图标。重复调用只生效一次，不会出现第二个图标。
pub fn install() {
    ITEM.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_some() {
            return;
        }
        let Some(class) = target_class() else {
            return;
        };
        // SAFETY: 全部在主线程、AppKit 已初始化后调用；对象生命周期由
        // 本结构持有（shutdown 前），菜单交给状态栏。
        unsafe {
            let bar: *mut Object = msg_send![class!(NSStatusBar), systemStatusBar];
            let status_item: *mut Object = msg_send![bar, statusItemWithLength: -1.0f64];
            if status_item.is_null() {
                return;
            }
            // 状态项是 autoreleased 的：必须自己持有，否则自动释放池一排空就悬空。
            let _: *mut Object = msg_send![status_item, retain];
            let Some(image) = brand_image().or_else(|| symbol("network")) else {
                let _: () = msg_send![bar, removeStatusItem: status_item];
                let _: () = msg_send![status_item, release];
                return;
            };
            let target: *mut Object = msg_send![class, alloc];
            let target: *mut Object = msg_send![target, init];
            let item = TrayItem {
                status_item,
                target,
                image,
                signature: String::new(),
            };
            refresh(&item);
            *slot = Some(item);
        }
    });
}

/// 应用退出时把原生对象全部还回去。
pub fn shutdown() {
    ITEM.with(|cell| {
        if let Some(item) = cell.borrow_mut().take() {
            // SAFETY: 与 install 的持有配对；removeStatusItem 后不再有引用进来。
            unsafe {
                let bar: *mut Object = msg_send![class!(NSStatusBar), systemStatusBar];
                let _: () = msg_send![bar, removeStatusItem: item.status_item];
                let _: () = msg_send![item.status_item, release];
                let _: () = msg_send![item.image, release];
                let _: () = msg_send![item.target, release];
            }
        }
    });
}

/// 按当前状态重建菜单；状态没变什么都不做。菜单正打开时跳过，
/// 由 [`TrayMsg::Resync`] 在菜单关闭后补上。
pub fn sync(model: &TrayModel) {
    ITEM.with(|cell| {
        let mut slot = cell.borrow_mut();
        let Some(item) = slot.as_mut() else {
            return;
        };
        if MENU_OPEN.with(Cell::get) {
            return;
        }
        let signature = format!(
            "{}\u{1}{}\u{1}{}\u{1}{}",
            model.names.join("\u{2}"),
            model.selected,
            model.toggle_label,
            model.toggle_enabled
        );
        if signature == item.signature {
            return;
        }
        item.signature = signature;
        // SAFETY: 同 install；菜单对象交给状态栏持有后即释放本地引用。
        unsafe { build_menu(item, model) };
    });
}

/// 取消隐藏应用（菜单栏图标点「打开 v2lite」时用）。
pub fn unhide_app() {
    // SAFETY: 主线程访问 NSApplication 单例。
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, unhide: ptr::null_mut::<Object>()];
    }
}

unsafe fn build_menu(item: &TrayItem, model: &TrayModel) {
    unsafe {
        let menu: *mut Object = msg_send![class!(NSMenu), alloc];
        let menu: *mut Object = msg_send![menu, initWithTitle: nsstring("v2lite")];
        let _: () = msg_send![menu, setAutoenablesItems: NO];
        let _: () = msg_send![menu, setDelegate: item.target];

        add_item(
            menu,
            item.target,
            &model.toggle_label,
            TAG_TOGGLE,
            false,
            model.toggle_enabled,
        );
        add_separator(menu);
        if model.names.is_empty() {
            add_item(menu, item.target, "未导入节点", -1, false, false);
        } else {
            for (index, name) in model.names.iter().enumerate() {
                let Ok(offset) = isize::try_from(index) else {
                    continue;
                };
                add_item(
                    menu,
                    item.target,
                    name,
                    TAG_NODE + offset,
                    index == model.selected,
                    true,
                );
            }
        }
        add_separator(menu);
        add_item(menu, item.target, "检查更新…", TAG_CHECK, false, true);
        add_item(menu, item.target, "打开 v2lite", TAG_SHOW, false, true);
        add_item(menu, item.target, "退出 v2lite", TAG_QUIT, false, true);

        let _: () = msg_send![item.status_item, setMenu: menu];
        let _: () = msg_send![menu, release];
        refresh(item);
    }
}

/// 把图标和内容重新推给 `MenuBarAgent`。macOS 27 上状态项由 `MenuBarAgent` 绘制，
/// 创建时它还取不到内容（"No server elements"），需要重推一次才会画出来。
unsafe fn refresh(item: &TrayItem) {
    unsafe {
        let button: *mut Object = msg_send![item.status_item, button];
        if button.is_null() {
            return;
        }
        let _: () = msg_send![button, setImage: item.image];
        let _: () = msg_send![button, setToolTip: nsstring("v2lite")];
        let _: () = msg_send![item.status_item, setLength: -1.0f64];
        let _: () = msg_send![item.status_item, setVisible: YES];
        let _: () = msg_send![button, setNeedsDisplay: YES];
        let _: () = msg_send![button, layoutSubtreeIfNeeded];
    }
}

/// 品牌标（彩色，不做模板渲染），缩到菜单栏尺寸。返回的图由调用方持有。
unsafe fn brand_image() -> Option<*mut Object> {
    unsafe {
        let data: *mut Object = msg_send![
            class!(NSData),
            dataWithBytes: BRAND_PNG.as_ptr().cast::<c_void>()
            length: BRAND_PNG.len()
        ];
        if data.is_null() {
            return None;
        }
        let image: *mut Object = msg_send![class!(NSImage), alloc];
        let image: *mut Object = msg_send![image, initWithData: data];
        if image.is_null() {
            return None;
        }
        let _: () = msg_send![image, setSize: NSSize::new(ICON_SIZE, ICON_SIZE)];
        Some(image)
    }
}

/// 系统符号图标（SF Symbols）。返回的图是 autoreleased，转成调用方持有。
unsafe fn symbol(name: &str) -> Option<*mut Object> {
    unsafe {
        let image: *mut Object = msg_send![
            class!(NSImage),
            imageWithSystemSymbolName: nsstring(name)
            accessibilityDescription: ptr::null_mut::<Object>()
        ];
        if image.is_null() {
            return None;
        }
        let _: *mut Object = msg_send![image, retain];
        Some(image)
    }
}

unsafe fn add_item(
    menu: *mut Object,
    target: *mut Object,
    title: &str,
    tag: isize,
    checked: bool,
    enabled: bool,
) {
    unsafe {
        let menu_item: *mut Object = msg_send![class!(NSMenuItem), alloc];
        let menu_item: *mut Object = msg_send![
            menu_item,
            initWithTitle: nsstring(title)
            action: sel!(v2liteTrayItem:)
            keyEquivalent: nsstring("")
        ];
        let _: () = msg_send![menu_item, setTarget: target];
        let _: () = msg_send![menu_item, setTag: tag];
        let _: () = msg_send![menu_item, setState: isize::from(checked)];
        let _: () = msg_send![menu_item, setEnabled: if enabled { YES } else { NO }];
        let _: () = msg_send![menu, addItem: menu_item];
        let _: () = msg_send![menu_item, release];
    }
}

unsafe fn add_separator(menu: *mut Object) {
    unsafe {
        let separator: *mut Object = msg_send![class!(NSMenuItem), separatorItem];
        let _: () = msg_send![menu, addItem: separator];
    }
}

fn nsstring(text: &str) -> *mut Object {
    let text = CString::new(text.replace('\0', "")).unwrap_or_default();
    // SAFETY: 传入的是以 NUL 结尾的 C 字符串，返回的 NSString 由系统持有。
    unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] }
}

fn target_class() -> Option<&'static Class> {
    static CLASS: OnceLock<Option<&'static Class>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        let mut decl = ClassDecl::new("V2LiteTrayTarget", class!(NSObject))?;
        // SAFETY: 传入的函数签名与对应 selector 一致，类名全局唯一。
        unsafe {
            decl.add_method(
                sel!(v2liteTrayItem:),
                handle_item as extern "C" fn(&Object, Sel, *mut Object),
            );
            decl.add_method(
                sel!(menuWillOpen:),
                menu_will_open as extern "C" fn(&Object, Sel, *mut Object),
            );
            decl.add_method(
                sel!(menuDidClose:),
                menu_did_close as extern "C" fn(&Object, Sel, *mut Object),
            );
        }
        Some(decl.register())
    })
}

extern "C" fn handle_item(_: &Object, _: Sel, sender: *mut Object) {
    // SAFETY: sender 是触发动作的 NSMenuItem。
    let tag: isize = unsafe { msg_send![sender, tag] };
    let msg = match tag {
        TAG_TOGGLE => Some(TrayMsg::Toggle),
        TAG_CHECK => Some(TrayMsg::CheckUpdate),
        TAG_SHOW => Some(TrayMsg::Show),
        TAG_QUIT => Some(TrayMsg::Quit),
        other if other >= TAG_NODE => usize::try_from(other - TAG_NODE).ok().map(TrayMsg::Select),
        _ => None,
    };
    if let Some(msg) = msg {
        push(msg);
    }
}

extern "C" fn menu_will_open(_: &Object, _: Sel, _: *mut Object) {
    MENU_OPEN.with(|open| open.set(true));
}

extern "C" fn menu_did_close(_: &Object, _: Sel, _: *mut Object) {
    MENU_OPEN.with(|open| open.set(false));
    push(TrayMsg::Resync);
}
