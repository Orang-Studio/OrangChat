mod api;
mod config;
mod e2ee;
pub mod media;
mod platform;
mod plugins;
mod realtime;
mod runtime;
mod theme;
pub mod thumbhash;
mod ui;

use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};
use ui::app::OrangChatApp;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    platform::ensure_linux_desktop_integration();
    platform::init_system_tray();
    Application::with_platform(gpui_platform::current_platform(false))
        .with_assets(ui::assets::OrangAssets)
        .run(|cx: &mut App| {
        cx.activate(true);
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        let res = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("OrangChat".into()),
                    ..Default::default()
                }),
                app_id: Some("lt.oranges.orangchat".into()),
                focus: true,
                show: true,
                ..Default::default()
            },
            |_window, cx| cx.new(OrangChatApp::new),
        );
        if let Err(err) = res {
            tracing::error!("Failed to open OrangChat window: {err:#}");
            eprintln!("Failed to open OrangChat window: {err:#}");
        }
    });
}