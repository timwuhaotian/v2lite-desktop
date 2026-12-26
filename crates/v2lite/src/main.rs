//! v2lite：极简液态玻璃 v2ray 客户端。开 = 全局 TUN 上网，关 = 完全恢复。

mod app;
mod assets;
mod glass;
mod import;
mod menu;
mod theme;
#[cfg(target_os = "macos")]
mod tray;
#[cfg(not(target_os = "macos"))]
#[path = "tray_stub.rs"]
mod tray;
#[cfg(target_os = "macos")]
mod update;

use gpui::{
    Application, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowOptions,
    point, prelude::*, px, size,
};

use crate::app::AppView;

fn main() {
    if std::env::args().any(|arg| arg == "--elevated-helper") {
        if let Err(err) = v2lite_runtime::run_helper() {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return;
    }
    env_logger::init();
    Application::new()
        .with_assets(assets::Assets)
        .run(|cx: &mut gpui::App| {
            menu::install(cx);
            #[cfg(target_os = "macos")]
            update::init(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(420.), px(660.)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("v2lite".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(20.), px(22.))),
                }),
                window_background: WindowBackgroundAppearance::Blurred,
                is_resizable: false,
                window_min_size: Some(size(px(420.), px(660.))),
                ..WindowOptions::default()
            };
            if let Err(err) =
                cx.open_window(options, |window, cx| cx.new(|cx| AppView::new(window, cx)))
            {
                log::error!("failed to open window: {err}");
                cx.quit();
            }
            cx.activate(true);
        });
}
