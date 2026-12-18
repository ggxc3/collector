#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod assets;
mod catalog;
mod dashboard;
mod github;
mod store;
mod ui;

use dashboard::Dashboard;
use gpui_kit::{
    AppContext, QuitMode, TitlebarOptions, WindowBounds, WindowOptions,
    component::{Theme, ThemeMode},
    px, size,
};
use store::Store;

fn error(message: String) {
    rfd::MessageDialog::new()
        .set_title("Collector")
        .set_description(message)
        .set_level(rfd::MessageLevel::Error)
        .show();
}

fn main() {
    #[cfg(all(feature = "preview", target_os = "macos"))]
    if std::env::args_os().any(|a| a == "--preview") {
        return ui_tests::render_desktop();
    }
    if let Ok(expected) = std::env::var("COLLECTOR_EXPECTED")
        && expected != env!("CARGO_PKG_VERSION")
    {
        return;
    }
    let store = match Store::new() {
        Ok(store) => store,
        Err(e) => return error(e.to_string()),
    };
    if !std::env::args_os().any(|s| s == "--original") {
        match store.start_update() {
            Ok(true) => return,
            Err(e) => error(format!("{e}\nSpustí sa pôvodný Collector.")),
            Ok(false) => {}
        }
    }
    gpui_kit::application()
        .with_assets(assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(1010.), px(644.)), cx)),
                window_min_size: Some(size(px(680.), px(470.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Collector".into()),
                    ..Default::default()
                }),
                app_id: Some("sk.ggxc3.collector".into()),
                ..Default::default()
            };
            let startup = store.clone();
            let task = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| Dashboard::new(store, window, cx))
            });
            cx.spawn(async move |cx| {
                if let Err(e) = task.await.and_then(|_| startup.confirm_window()) {
                    if std::env::var_os("COLLECTOR_LAUNCH").is_none() {
                        error(format!("Nepodarilo sa otvoriť okno.\n{e:#}"));
                    }
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
}

#[cfg(any(test, all(feature = "preview", target_os = "macos")))]
mod ui_tests;
