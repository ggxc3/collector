use super::*;
use gpui_kit::{AnyWindowHandle, base::Root, test::TestWindowExt};
use semver::Version;
use std::time::Instant;

fn sample(
    store: Store,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::Context<Dashboard>,
) -> Dashboard {
    let mut dash = Dashboard::load(store, window, cx);
    for (n, item) in dash.items.iter_mut().enumerate().skip(1) {
        let version = Version::new(0, if n == 1 { 4 } else { 2 }, 0);
        item.installed = Some(store::Installed {
            version: version.clone(),
            exe: "nonexistent".into(),
            previous: None,
        });
        item.offer = Some(github::Offer::fixture(version));
    }
    dash.checked = Some(Instant::now());
    dash
}

#[cfg(test)]
use gpui_kit::TestAppContext;

#[cfg(test)]
#[gpui_kit::test]
fn desktop_and_update_controls_are_separate(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let store = Store {
        root: tmp.path().into(),
        tools: tmp.path().join("tools"),
    };
    cx.update(gpui_kit::init);
    let mut view = None;
    let handle: AnyWindowHandle = cx
        .open_window(size(px(680.), px(470.)), |window, cx| {
            let dash = cx.new(|cx| sample(store, window, cx));
            view = Some(dash.clone());
            Root::new(dash, window, cx)
        })
        .into();
    let view = view.unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find(("tile", 1usize)).visible());
        assert!(window.try_find(("badge", 1usize)).is_none());
        view.update(cx, |dashboard, cx| {
            dashboard.items[1].offer = Some(github::Offer::fixture(Version::new(0, 5, 0)));
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.find(("badge", 1usize)).visible());
        assert!(window.try_find(("badge", 2usize)).is_none());
        window.click(("tile", 1usize), cx);
        window.render_frame(cx);
        assert!(view.read(cx).notice.as_ref().unwrap().1);
        assert!(!view.read(cx).items[1].busy);
        window.click("updates", cx);
        window.render_frame(cx);
        assert!(window.find(("download", 1usize)).visible());
        assert!(window.find(("start", 2usize)).visible());
        window.click("back", cx);
        window.render_frame(cx);
        window.click("add", cx);
        window.render_frame(cx);
        assert!(window.find("shortcut").visible());
        assert!(window.find("import").visible());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.find(("tile", 2usize)).visible());
    })
    .unwrap();
    assert!(!tmp.path().join("installed").exists());
}

#[cfg(all(feature = "preview", target_os = "macos"))]
pub fn render_desktop() {
    use gpui_kit::{HeadlessAppContext, platform};
    use std::sync::Arc;
    let mut cx = HeadlessAppContext::with_platform(
        platform::current_platform(true).text_system(),
        Arc::new(assets::Assets),
        platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
    });
    let tmp = tempfile::tempdir().unwrap();
    for (width, height) in [(1010., 644.), (680., 470.)] {
        let store = Store {
            root: tmp.path().into(),
            tools: tmp.path().join("tools"),
        };
        let mut view = None;
        let handle: AnyWindowHandle = cx
            .open_window(size(px(width), px(height)), |window, cx| {
                let dash = cx.new(|cx| sample(store, window, cx));
                view = Some(dash.clone());
                cx.new(|cx| Root::new(dash, window, cx))
            })
            .unwrap()
            .into();
        let view = view.unwrap();
        for page in ["desktop", "offers", "updates", "add"] {
            cx.update_window(handle, |_, window, cx| {
                if page == "offers" {
                    view.update(cx, |dashboard, cx| {
                        dashboard.items[1].offer =
                            Some(github::Offer::fixture(Version::new(0, 5, 0)));
                        dashboard.items[2].installed = None;
                        cx.notify();
                    });
                } else if page != "desktop" {
                    window.click(page, cx);
                }
            })
            .unwrap();
            for _ in 0..3 {
                cx.run_until_parked();
                cx.update_window(handle, |_, window, cx| window.render_frame(cx))
                    .unwrap();
            }
            cx.capture_screenshot(handle)
                .unwrap()
                .save(format!("target/{page}-{width}.png"))
                .unwrap();
        }
    }
}
