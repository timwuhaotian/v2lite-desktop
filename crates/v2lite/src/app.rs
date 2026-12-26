//! 单窗口。只有当前请求成功后，开关才显示「已保护」。

mod sheet;
mod view;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::StreamExt;
use gpui::{AppContext, Context, Entity, FocusHandle, ScrollHandle, Task, Window};
use v2lite_link::{Node, parse_links};
use v2lite_runtime::{RuntimeError, Store, TunnelManager, tcp_ping};

use crate::import::ImportField;
#[cfg(target_os = "macos")]
use crate::tray::TrayMsg;
use crate::tray::{self, TrayModel};

#[derive(PartialEq)]
enum Phase {
    Off,
    Starting,
    On,
    Stopping,
    Failed(&'static str),
    StopFailed,
}

#[derive(Clone, Copy)]
enum Latency {
    Pending,
    Unreachable,
    Measured(u16),
}

pub struct AppView {
    focus: FocusHandle,
    nodes: Vec<Node>,
    selected: usize,
    scroll: ScrollHandle,
    rtts: Vec<Latency>,
    phase: Phase,
    progress: f32,
    anim: Option<Task<()>>,
    ping_task: Option<Task<()>>,
    tunnel: Arc<Mutex<TunnelManager>>,
    pending_change: bool,
    store: Option<Store>,
    sheet: Option<Entity<ImportField>>,
    notice: Option<String>,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = Store::new().ok();
        let nodes = store
            .as_ref()
            .and_then(Store::load_links)
            .and_then(|s| parse_links(&s).ok())
            .unwrap_or_default();
        let selected = store
            .as_ref()
            .and_then(Store::load_selected)
            .filter(|&i| i < nodes.len())
            .unwrap_or(0);
        let focus = cx.focus_handle().tab_stop(false);
        window.focus(&focus);
        let mut view = Self {
            focus,
            nodes,
            selected,
            scroll: ScrollHandle::new(),
            rtts: vec![],
            phase: Phase::Off,
            progress: 0.,
            anim: None,
            ping_task: None,
            tunnel: Arc::new(Mutex::new(TunnelManager::new())),
            pending_change: false,
            store,
            sheet: None,
            notice: None,
        };
        view.scroll.scroll_to_item(selected);
        view.start_pings(cx);
        #[cfg(target_os = "macos")]
        Self::start_tray(cx);
        cx.on_window_closed(|cx| cx.quit()).detach();
        let tunnel = Arc::clone(&view.tunnel);
        // 菜单退出与关闭窗口共用清理路径。
        gpui::App::on_app_quit(cx, move |_| {
            if let Ok(mut mgr) = tunnel.lock() {
                let _ = mgr.stop();
            }
            crate::tray::shutdown();
            std::future::ready(())
        })
        .detach();
        view
    }

    fn start_pings(&mut self, cx: &mut Context<Self>) {
        self.rtts = vec![Latency::Pending; self.nodes.len()];
        if self.nodes.is_empty() {
            return;
        }
        let mut targets: Vec<_> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (i, n.server.clone(), n.port))
            .collect();
        targets.swap(0, self.selected);
        self.ping_task = Some(cx.spawn(async move |this, cx| {
            loop {
                for (index, host, port) in &targets {
                    let (host, port) = (host.clone(), *port);
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            tcp_ping(&host, port, Duration::from_millis(1200))
                                .rtt
                                .map_or(Latency::Unreachable, |rtt| {
                                    Latency::Measured(
                                        u16::try_from(rtt.as_millis()).unwrap_or(u16::MAX),
                                    )
                                })
                        })
                        .await;
                    if this
                        .update(cx, |this, cx| {
                            this.rtts[*index] = result;
                            cx.notify();
                        })
                        .is_err()
                    {
                        return;
                    }
                }
                cx.background_executor().timer(Duration::from_secs(5)).await;
            }
        }));
    }

    fn animate_to(&mut self, target: f32, cx: &mut Context<Self>) {
        self.anim = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let done = this.update(cx, |this, cx| {
                    this.progress += (target - this.progress) * 0.22;
                    let done = (target - this.progress).abs() < 0.01;
                    if done {
                        this.progress = target;
                    }
                    cx.notify();
                    done
                });
                if !matches!(done, Ok(false)) {
                    break;
                }
            }
        }));
    }

    fn toggle_power(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.nodes.is_empty() {
            self.open_import(window, cx);
        } else {
            self.toggle_connection(cx);
        }
    }

    /// 只管开关，不弹导入面板（菜单栏用）。
    fn toggle_connection(&mut self, cx: &mut Context<Self>) {
        if self.phase != Phase::Stopping {
            self.request_power(matches!(self.phase, Phase::Off | Phase::Failed(_)), cx);
        }
    }

    /// 菜单栏图标：建一次；菜单动作经 channel 送达，收一条处理一条
    /// （不轮询，也不在菜单跟踪期间重入 gpui）。
    #[cfg(target_os = "macos")]
    fn start_tray(cx: &mut Context<Self>) {
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        tray::attach(tx);
        cx.spawn(async move |this, cx| {
            // 等应用完成启动后再建状态栏图标：过早创建时 macOS 27 的场景化状态项
            // 窗口高度为 0，不会排进菜单栏。
            cx.background_executor()
                .timer(Duration::from_millis(1500))
                .await;
            let alive = this
                .update(cx, |this, _cx| {
                    tray::install();
                    this.sync_tray();
                })
                .is_ok();
            if !alive {
                return;
            }
            while let Some(msg) = rx.next().await {
                let alive = this
                    .update(cx, |this, cx| {
                        this.apply_tray(&[msg], cx);
                        this.sync_tray();
                    })
                    .is_ok();
                if !alive {
                    return;
                }
            }
        })
        .detach();
    }

    #[cfg(target_os = "macos")]
    fn apply_tray(&mut self, msgs: &[TrayMsg], cx: &mut Context<Self>) {
        for msg in msgs {
            match msg {
                TrayMsg::Toggle => self.toggle_connection(cx),
                TrayMsg::Select(index) => self.select_node(*index, cx),
                TrayMsg::CheckUpdate => crate::update::check_from_tray(cx),
                TrayMsg::Show => {
                    tray::unhide_app();
                    cx.activate(true);
                    for handle in cx.windows() {
                        let _ = cx.update_window(handle, |_, window, _| window.activate_window());
                    }
                }
                TrayMsg::Quit => cx.quit(),
                // 菜单刚关闭，补一次同步即可（sync 自己判断要不要重建）。
                TrayMsg::Resync => {}
            }
        }
    }

    /// 把当前状态同步给菜单栏菜单。
    fn sync_tray(&self) {
        let toggle_label = match self.phase {
            Phase::Off | Phase::Failed(_) => "连接",
            Phase::Starting => "正在开启…",
            Phase::On | Phase::StopFailed => "断开连接",
            Phase::Stopping => "正在断开…",
        };
        tray::sync(&TrayModel {
            names: self.nodes.iter().map(|node| node.name.clone()).collect(),
            selected: self.selected,
            toggle_label: toggle_label.to_owned(),
            toggle_enabled: !self.nodes.is_empty() && self.phase != Phase::Stopping,
        });
    }

    fn select_node(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.nodes.len() || index == self.selected {
            return;
        }
        self.selected = index;
        self.scroll.scroll_to_item(index);
        if let Some(store) = &self.store {
            store.save_selected(index);
        }
        self.node_changed(cx);
    }

    fn node_changed(&mut self, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Starting | Phase::On => self.request_power(true, cx),
            Phase::Failed(_) => self.phase = Phase::Off,
            _ => {}
        }
        self.sync_tray();
        cx.notify();
    }

    // 授权期间也能取消或换节点。串行执行，只处理最后一次意图，
    // 不让迟到的启动结果覆盖新状态。
    fn request_power(&mut self, on: bool, cx: &mut Context<Self>) {
        let busy = matches!(self.phase, Phase::Starting | Phase::Stopping);
        self.phase = if on { Phase::Starting } else { Phase::Stopping };
        self.animate_to(if on { 0.5 } else { 0. }, cx);
        self.sync_tray();
        cx.notify();
        if busy {
            self.pending_change = true;
        } else {
            self.apply_power(cx);
        }
    }

    fn apply_power(&mut self, cx: &mut Context<Self>) {
        let starting = self.phase == Phase::Starting;
        let node = starting.then(|| self.nodes[self.selected].clone());
        let tunnel = Arc::clone(&self.tunnel);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let mut mgr = tunnel.lock().map_err(|_| "请退出并重新打开 v2lite")?;
                    if let Some(node) = node {
                        mgr.start(&node)
                    } else {
                        mgr.stop()
                    }
                    .map_err(|e| match e {
                        RuntimeError::HelperNotElevated => "请重试，并在系统弹窗中允许管理员授权",
                        RuntimeError::HelperNotReady => "后台服务未就绪，请退出并重新打开 v2lite",
                        RuntimeError::SingBoxNotFound => "缺少连接组件，请重新安装 v2lite",
                        RuntimeError::Config(_) => "配置无法使用，请重新导入分享链接",
                        RuntimeError::Store(_) => "无法保存配置，请检查文件夹权限",
                        _ => "请检查网络，或选择其他节点重试",
                    })
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if std::mem::take(&mut this.pending_change) {
                    this.apply_power(cx);
                    return;
                }
                this.phase = match (starting, result) {
                    (true, Ok(())) => Phase::On,
                    (true, Err(err)) => Phase::Failed(err),
                    (false, Ok(())) => Phase::Off,
                    (false, Err(_)) => Phase::StopFailed,
                };
                this.animate_to(
                    if matches!(this.phase, Phase::On | Phase::StopFailed) {
                        1.
                    } else {
                        0.
                    },
                    cx,
                );
                this.sync_tray();
                cx.notify();
            });
        })
        .detach();
    }
}
