use super::*;
use gpui_kit::{AnyWindowHandle, base::Root, test::TestWindowExt};
use semver::Version;
use std::time::Instant;

fn sample(
    store: Store,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::Context<Dashboard>,
) -> Dashboard {
    std::fs::write(
        store.root.join("apps.toml"),
        "[[app]]\nid='unauthorized'\nname='Extra'\nrepo='org/extra'",
    )
    .unwrap();
    let mut dash = Dashboard::load(store, window, cx);
    assert_eq!(
        dash.items.len(),
        catalog::parse(catalog::BUILTINS).unwrap().len() + 1
    );
    let now = jiff::Timestamp::now().as_second();
    for (n, item) in dash.items.iter_mut().enumerate().skip(1) {
        let version = Version::new(0, if n == 1 { 4 } else { 2 }, 0);
        item.installed = Some(store::Installed {
            version: version.clone(),
            exe: "nonexistent".into(),
            other: None,
            bundled: false,
            updated_at: Some(now - if n == 1 { 12 * 60 } else { 3 * 3600 }),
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
        let tile_size = window.find(("tile", 1usize)).bounds().size;
        assert!(tile_size.width <= px(150.) && tile_size.height <= px(140.));
        assert!(window.try_find(("badge", 1usize)).is_none());
        view.update(cx, |dashboard, cx| {
            dashboard.items[0].offer = Some(github::Offer::fixture(Version::new(1, 0, 0)));
            dashboard.items[1].offer = Some(github::Offer::fixture(Version::new(0, 5, 0)));
            assert_eq!(dashboard.count(), 1);
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.find(("badge", 1usize)).visible());
        assert!(window.find(("badge", 1usize)).bounds().size.width >= px(28.));
        assert!(window.try_find(("badge", 2usize)).is_none());
        window.click(("tile", 1usize), cx);
        window.render_frame(cx);
        assert!(view.read(cx).notice.as_ref().unwrap().1);
        assert!(view.read(cx).items[1].busy.is_none());
        window.click("updates", cx);
        window.render_frame(cx);
        assert!(window.find(("download", 1usize)).visible());
        assert!(window.find(("start", 2usize)).visible());
        assert!(window.try_find("add").is_none());
        assert!(window.try_find(("start", 0usize)).is_none());
        assert!(window.try_find(("download", 0usize)).is_none());
        assert!(window.find("self-update").visible());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.find(("tile", 2usize)).visible());
    })
    .unwrap();
    assert!(!tmp.path().join("installed").exists());
}

#[cfg(test)]
#[gpui_kit::test]
fn collector_footer_only_allows_forward_updates_even_with_a_legacy_choice(cx: &mut TestAppContext) {
    use dashboard::{History, Op, Page, Work};
    let temp = tempfile::tempdir().unwrap();
    let db = Store {
        root: temp.path().into(),
        tools: temp.path().join("tools"),
    };
    cx.update(gpui_kit::init);
    let mut view = None;
    let handle: AnyWindowHandle = cx
        .open_window(size(px(680.), px(470.)), |window, cx| {
            let entity = cx.new(|cx| sample(db, window, cx));
            view = Some(entity.clone());
            Root::new(entity, window, cx)
        })
        .into();
    let view = view.unwrap();
    let running = store::current_version();
    let older = Version::new(0, 0, 1);
    let newer = Version::new(running.major + 1, 0, 0);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |dashboard, cx| {
            let item = &mut dashboard.items[0];
            item.installed.as_mut().unwrap().other = Some(older.clone());
            item.offer = Some(github::Offer::fixture(newer.clone()));
            assert!(item.available().is_some());
            assert!(!item.pending());
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.find("self-update").visible());
        assert!(window.try_find("self-rollback").is_none());
        view.update(cx, |dashboard, cx| {
            for op in [
                Op::Page(Page::Versions(0)),
                Op::FindPrevious(0),
                Op::Run(0, Work::Switch),
                Op::Run(0, Work::OpenOnce),
                Op::Run(0, Work::FetchPrevious),
            ] {
                dashboard.action(op, window, cx);
                assert!(matches!(dashboard.page, Page::Desktop));
                assert!(matches!(dashboard.items[0].history, History::Unknown));
                assert!(dashboard.items[0].busy.is_none());
            }
            let item = &mut dashboard.items[0];
            item.installed.as_mut().unwrap().version = older;
            item.offer = Some(github::Offer::fixture(running.clone()));
            assert!(!item.pending());
            assert!(item.available().is_none());
            item.installed.as_mut().unwrap().version = newer.clone();
            item.installed.as_mut().unwrap().other = Some(running);
            item.offer = Some(github::Offer::fixture(newer));
            assert!(item.pending());
            assert!(item.available().is_none());
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.find("self-update").visible());
        assert!(window.try_find("self-rollback").is_none());
        window.click("updates", cx);
        window.render_frame(cx);
        assert!(window.try_find(("versions", 0usize)).is_none());
        assert!(window.find(("versions", 1usize)).visible());
        assert!(window.find(("versions", 2usize)).visible());
        assert!(window.try_find("self-rollback").is_none());
    })
    .unwrap();
    assert!(!temp.path().join("installed").exists());
}

#[cfg(test)]
#[gpui_kit::test]
fn compact_grid_and_update_sheet_scroll_independently(cx: &mut TestAppContext) {
    use gpui_kit::{ScrollDelta, point};
    let tmp = tempfile::tempdir().unwrap();
    let store = Store {
        root: tmp.path().into(),
        tools: tmp.path().join("tools"),
    };
    cx.update(gpui_kit::init);
    let handle: AnyWindowHandle = cx
        .open_window(size(px(680.), px(470.)), |window, cx| {
            let dash = cx.new(|cx| {
                let mut dash = sample(store, window, cx);
                for n in dash.items.len()..=32 {
                    let mut spec = dash.items[1].spec.clone();
                    spec.id = format!("demo-{n}");
                    spec.name = format!("Dlhý názov aplikácie číslo {n}");
                    dash.items.push(dashboard::Item {
                        spec,
                        installed: dash.items[1].installed.clone(),
                        offer: None,
                        error: None,
                        busy: None,
                        history: Default::default(),
                        checking: false,
                    });
                }
                dash
            });
            Root::new(dash, window, cx)
        })
        .into();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let first = window.find(("tile", 1usize)).bounds();
        assert_eq!(
            first.origin.y,
            window.find(("tile", 4usize)).bounds().origin.y
        );
        assert!(
            window
                .try_find(("tile", 32usize))
                .is_none_or(|t| !t.visible())
        );
        let to_end = ScrollDelta::Pixels(point(px(0.), px(-5000.)));
        window.scroll(("tile", 1usize), to_end, cx);
        window.render_frame(cx);
        assert!(window.find(("tile", 32usize)).visible());
        window.click("updates", cx);
        window.render_frame(cx);
        assert!(window.find(("start", 1usize)).visible());
        assert!(
            window
                .try_find(("start", 32usize))
                .is_none_or(|t| !t.visible())
        );
        window.scroll(("start", 1usize), to_end, cx);
        window.render_frame(cx);
        assert!(window.find(("start", 32usize)).visible());
        assert!(window.find("self-update").visible());
    })
    .unwrap();
}

#[cfg(test)]
fn local_pair(store: &Store) -> catalog::AppSpec {
    use sha2::{Digest, Sha256};
    use std::fs;
    let app = catalog::parse(catalog::BUILTINS).unwrap().remove(0);
    let package = app.package().unwrap();
    let bundle = store.tools.join(&app.id);
    let previous = bundle.join(&package.bin);
    fs::create_dir_all(previous.parent().unwrap()).unwrap();
    fs::write(previous, b"old").unwrap();
    fs::write(bundle.join("version.txt"), b"0.4.0").unwrap();
    let dir = store.root.join("installed").join(&app.id);
    let current = dir.join("build-ui").join(&package.bin);
    fs::create_dir_all(current.parent().unwrap()).unwrap();
    fs::write(current, b"new").unwrap();
    let state = serde_json::json!({
        "current": {
            "version": "0.5.0", "folder": "build-ui",
            "hash": hex::encode(Sha256::digest(b"new")),
            "updated_at": 1_700_000_000
        },
        "previous": null
    });
    fs::write(dir.join("active.json"), state.to_string()).unwrap();
    app
}

#[cfg(test)]
#[gpui_kit::test]
fn version_controls_round_trip_without_opening_a_tool_or_redownloading(cx: &mut TestAppContext) {
    use dashboard::{History, Page};
    if !cfg!(any(windows, target_os = "macos")) {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let db = Store {
        root: tmp.path().into(),
        tools: tmp.path().join("tools"),
    };
    let spec = local_pair(&db);
    let v4 = Version::new(0, 4, 0);
    let v5 = Version::new(0, 5, 0);
    cx.update(gpui_kit::init);
    let mut view = None;
    let handle: AnyWindowHandle = cx
        .open_window(size(px(680.), px(470.)), |window, cx| {
            let dash = cx.new(|cx| {
                let mut dash = Dashboard::load(db.clone(), window, cx);
                dash.items[1].offer = Some(github::Offer::fixture(v5.clone()));
                dash
            });
            view = Some(dash.clone());
            Root::new(dash, window, cx)
        })
        .into();
    let view = view.unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(("tile-versions", 1usize), cx);
        window.render_frame(cx);
        assert!(matches!(view.read(cx).page, Page::Versions(1)));
        assert!(matches!(view.read(cx).items[1].history, History::Unknown));
        assert!(view.read(cx).notice.is_none(), "number must not launch app");
        assert!(window.find(("open-once", 1usize)).visible());
        assert!(window.find(("switch-version", 1usize)).visible());
        assert!(window.try_find(("fetch-previous", 1usize)).is_none());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(matches!(view.read(cx).page, Page::Desktop));
        window.click("updates", cx);
        window.render_frame(cx);
        assert!(window.try_find(("versions", 0usize)).is_none());
        window.click(("versions", 1usize), cx);
        window.render_frame(cx);
        assert!(window.find(("open-active", 1usize)).visible());
        window.click(("switch-version", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(db.installed(&spec).unwrap().unwrap().version, v4);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(view.read(cx).count(), 0);
        assert!(view.read(cx).items[1].using_previous());
        assert!(view.read(cx).notice.is_none());
        assert!(window.find(("switch-version", 1usize)).visible());
        window.click("versions-back", cx);
        window.render_frame(cx);
        assert!(matches!(view.read(cx).page, Page::Updates));
        assert!(window.try_find(("download", 1usize)).is_none());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find(("badge", 1usize)).is_none());
        assert!(window.find(("restore", 1usize)).visible());
        view.update(cx, |dashboard, cx| {
            dashboard.items[1].offer = Some(github::Offer::fixture(Version::new(0, 6, 0)));
            cx.notify();
        });
        window.render_frame(cx);
        assert_eq!(view.read(cx).count(), 1);
        assert!(window.find(("badge", 1usize)).visible());
        view.update(cx, |dashboard, cx| {
            dashboard.items[1].offer = None;
            cx.notify();
        });
        window.render_frame(cx);
        window.click(("restore", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(db.installed(&spec).unwrap().unwrap().version, v5);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("restore", 1usize)).is_none());
        assert!(!view.read(cx).items[1].using_previous());
        assert!(!view.read(cx).notice.as_ref().unwrap().1);
    })
    .unwrap();
}

#[cfg(test)]
#[gpui_kit::test]
fn fresh_install_offers_a_download_only_after_lookup_and_keeps_open_available(
    cx: &mut TestAppContext,
) {
    use dashboard::History;
    let tmp = tempfile::tempdir().unwrap();
    let db = Store {
        root: tmp.path().into(),
        tools: tmp.path().join("tools"),
    };
    cx.update(gpui_kit::init);
    let mut view = None;
    let handle: AnyWindowHandle = cx
        .open_window(size(px(680.), px(470.)), |window, cx| {
            let dash = cx.new(|cx| {
                let mut dash = sample(db, window, cx);
                dash.items[2].history = History::Checking;
                dash
            });
            view = Some(dash.clone());
            Root::new(dash, window, cx)
        })
        .into();
    let view = view.unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(("tile-versions", 2usize), cx);
        window.render_frame(cx);
        assert!(window.find(("open-active", 2usize)).visible());
        assert!(window.try_find(("find-previous", 2usize)).is_none());
        for state in [
            History::Failed("GitHub nie je dostupný.".into()),
            History::Empty,
        ] {
            view.update(cx, |dashboard, cx| {
                dashboard.items[2].history = state;
                cx.notify();
            });
            window.render_frame(cx);
            assert!(window.find(("find-previous", 2usize)).visible());
            assert!(window.find(("open-active", 2usize)).visible());
            assert!(window.try_find(("fetch-previous", 2usize)).is_none());
            assert!(window.try_find(("switch-version", 2usize)).is_none());
        }
        view.update(cx, |dashboard, cx| {
            dashboard.items[2].history =
                History::Available(github::Offer::fixture(Version::new(0, 1, 1)));
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.find(("fetch-previous", 2usize)).visible());
        assert!(window.try_find(("open-once", 2usize)).is_none());
        assert!(window.try_find(("switch-version", 2usize)).is_none());
        assert!(view.read(cx).items[2].busy.is_none());
        assert_eq!(view.read(cx).count(), 0);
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
        let second = cx.update(|cx| view.read(cx).items[2].installed.clone());
        for page in [
            "desktop",
            "offers",
            "updates",
            "versions",
            "older",
            "rollback-desktop",
            "rollback-list",
            "archive",
        ] {
            cx.update_window(handle, |_, window, cx| {
                if page == "offers" {
                    view.update(cx, |dashboard, cx| {
                        dashboard.items[1].offer =
                            Some(github::Offer::fixture(Version::new(0, 5, 0)));
                        dashboard.items[0].offer =
                            Some(github::Offer::fixture(Version::new(1, 0, 0)));
                        dashboard.items[2].installed = None;
                        cx.notify();
                    });
                } else if page == "versions" {
                    view.update(cx, |dashboard, cx| {
                        dashboard.items[0].offer = None;
                        dashboard.items[2].installed = second.clone();
                        let app = dashboard.items[1].installed.as_mut().unwrap();
                        app.other = Some(app.version.clone());
                        app.version = Version::new(0, 5, 0);
                        cx.notify();
                    });
                    window.render_frame(cx);
                    window.click(("versions", 1usize), cx);
                } else if page == "older" {
                    view.update(cx, |dashboard, cx| {
                        let app = dashboard.items[1].installed.as_mut().unwrap();
                        std::mem::swap(&mut app.version, app.other.as_mut().unwrap());
                        app.updated_at = Some(jiff::Timestamp::now().as_second() - 3 * 86400);
                        cx.notify();
                    });
                } else if page == "rollback-desktop" {
                    window.click("versions-close", cx);
                } else if page == "rollback-list" || page == "updates" {
                    window.click("updates", cx);
                } else if page == "archive" {
                    view.update(cx, |dashboard, cx| {
                        dashboard.items[2].history = dashboard::History::Available(
                            github::Offer::fixture(Version::new(0, 1, 1)),
                        );
                        cx.notify();
                    });
                    window.click(("versions", 2usize), cx);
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
