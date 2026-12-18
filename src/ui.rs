use crate::dashboard::{Dashboard, Item, Op, Page};
use crate::store::current_version;
use gpui_kit::{
    component::{Sizable, StyledExt, h_flex, spinner::Spinner, tooltip::Tooltip, v_flex},
    prelude::*,
    *,
};

const MINT: u32 = 0x94f8dc;
const MUTED: u32 = 0xb5c9d7;

fn icon(name: &str, side: f32) -> gpui_kit::component::Icon {
    gpui_kit::component::Icon::default()
        .path(format!("icons/{name}.svg"))
        .size(px(side))
}

fn label(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px((size * 1.35).ceil()))
        .child(text.into())
}

fn button(
    id: impl Into<ElementId>,
    name: impl Into<String>,
    op: Op,
    cx: &Context<Dashboard>,
) -> gpui_kit::base::ObservedElement<Stateful<Div>> {
    let name = name.into();
    h_flex()
        .id(id)
        .test_support()
        .role(Role::Button)
        .aria_label(name.clone())
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .flex_none()
        .justify_center()
        .gap_2()
        .rounded(px(11.))
        .border_1()
        .border_color(transparent_black())
        .hover(|d| match op {
            Op::Download(_) | Op::Restart => d.bg(white()),
            Op::Open(_) => d.bg(rgba(0xffffff12)).border_color(rgba(0xffffff30)),
            _ => d.bg(rgba(0xffffff1c)),
        })
        .active(|d| {
            if matches!(op, Op::Download(_)) {
                d.bg(rgb(0x64dbc9))
            } else {
                d.bg(rgba(0xffffff33))
            }
        })
        .focus_visible(|d| d.border_color(rgb(MINT)))
        .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.action(op, window, cx);
        }))
        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
            if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                cx.stop_propagation();
                this.action(op, window, cx);
            }
        }))
}

fn app_icon(id: &str, name: &str, side: f32) -> AnyElement {
    let path = match id {
        "100mscript" => "100mscript.png",
        "xmltocsv" => "xmltocsv.svg",
        "collector" => "collector.svg",
        _ => {
            let colors = [0x4abcae, 0x538ccf, 0xdb8258, 0x6967b3, 0xba6986];
            let slot = name
                .as_bytes()
                .iter()
                .fold(0usize, |sum, &v| sum + v as usize)
                % colors.len();
            return h_flex()
                .justify_center()
                .size(px(side * 0.88))
                .rounded(px(side * 0.22))
                .bg(rgb(colors[slot]))
                .border_1()
                .border_color(rgba(0xffffff44))
                .text_size(px(side * 0.38))
                .font_semibold()
                .child(name.chars().take(2).collect::<String>().to_uppercase())
                .into_any_element();
        }
    };
    img(path)
        .size(px(side))
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}

fn download_label(item: &Item) -> String {
    let Some(offer) = item.available() else {
        return "Skontrolovať verzie".into();
    };
    let verb = if item.installed.is_some() {
        "Aktualizovať"
    } else {
        "Nainštalovať"
    };
    format!(
        "{verb} {} · {} ({:.1} MB)",
        item.spec.name,
        offer.version,
        offer.size_mb()
    )
}

fn notification(n: usize, item: &Item, cx: &Context<Dashboard>) -> AnyElement {
    let update = item.installed.is_some();
    let fill = if update { MINT } else { 0xe0f3ff };
    let mut badge = button(("badge", n), download_label(item), Op::Download(n), cx)
        .size(px(32.))
        .rounded_full()
        .bg(rgb(fill))
        .text_color(rgb(0x062335))
        .border_2()
        .border_color(rgb(0x15344a))
        .shadow_sm();
    badge = if item.busy {
        badge.child(Spinner::new().small())
    } else {
        badge.child(icon(
            if update {
                "arrow-down-to-line"
            } else {
                "cloud-download"
            },
            17.,
        ))
    };
    div()
        .absolute()
        .top(px(9.))
        .right(px(33.))
        .child(badge)
        .into_any_element()
}

fn timestamp(item: &Item) -> Option<String> {
    let seconds = item.installed.as_ref()?.updated_at?;
    let time = jiff::Timestamp::from_second(seconds)
        .ok()?
        .to_zoned_datetime(jiff::tz::TimeZone::system());
    Some(time.strftime("%d. %m. %Y · %H:%M").to_string())
}

fn tile(index: usize, item: &Item, caption: &str, mut tip: String, cx: &Context<Dashboard>) -> Div {
    let id = &item.spec.id;
    let name = &item.spec.name;
    let stamp = timestamp(item);
    if let Some(time) = &stamp {
        tip.push_str(&format!(" • {} {time}", item.date_label()));
    }
    let action = button(("tile", index), tip, Op::Open(index), cx)
        .flex_col()
        .justify_start()
        .pt(px(14.))
        .gap_0()
        .size_full()
        .rounded(px(20.))
        .child(
            h_flex()
                .size(px(92.))
                .justify_center()
                .child(app_icon(id, name, 90.)),
        )
        .child(
            label(name.to_owned(), 16.)
                .mt_2()
                .font_semibold()
                .max_w(px(144.))
                .truncate(),
        )
        .child(
            label(caption.to_owned(), 12.)
                .mt(px(3.))
                .text_color(rgb(0xd0e2ef))
                .truncate()
                .max_w(px(144.)),
        )
        .when_some(stamp, |d, time| {
            d.child(
                h_flex()
                    .gap_1p5()
                    .mt(px(4.))
                    .text_color(rgb(0xd0e2ef))
                    .child(icon("clock", 12.))
                    .child(label(time, 12.)),
            )
        });
    div()
        .relative()
        .flex_none()
        .w(px(178.))
        .h(px(194.))
        .child(action)
}

impl Dashboard {
    fn header(&self, cx: &Context<Self>) -> Div {
        let count = self.count();
        let mut tabs = h_flex()
            .rounded(px(14.))
            .p_1()
            .gap_1()
            .bg(rgba(0x06162577))
            .border_1()
            .border_color(rgba(0xffffff22));
        for (page, id, title, symbol) in [
            (Page::Desktop, "desktop", "Plocha", "layout-grid"),
            (
                Page::Updates,
                "updates",
                "Aktualizácie",
                "circle-arrow-down",
            ),
        ] {
            let active = self.page == page;
            tabs = tabs.child(
                button(id, title, Op::Page(page), cx)
                    .px_4()
                    .h(px(34.))
                    .text_color(rgb(if active { 0xffffff } else { MUTED }))
                    .when(active, |d| {
                        d.bg(rgba(0xffffff20)).border_color(rgba(0xffffff18))
                    })
                    .child(icon(symbol, 16.))
                    .child(label(title, 14.).font_medium())
                    .when(page == Page::Updates && count > 0, |d| {
                        d.child(
                            label(count.to_string(), 12.)
                                .font_semibold()
                                .px_1p5()
                                .rounded_full()
                                .bg(rgb(MINT))
                                .text_color(rgb(0x082e35)),
                        )
                    }),
            );
        }
        h_flex()
            .flex_none()
            .px(px(27.))
            .h(px(88.))
            .gap_3()
            .child(
                h_flex()
                    .flex_1()
                    .gap_2p5()
                    .child(app_icon("collector", "Collector", 39.))
                    .child(label("Collector", 22.).font_semibold()),
            )
            .child(tabs)
    }

    fn desktop(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut grid = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .w_full()
            .p(px(20.))
            .pt(px(14.));
        for (n, item) in self.items.iter().enumerate().skip(1) {
            let caption = if item.busy {
                "Sťahujem…".into()
            } else if let Some(app) = &item.installed {
                format!("v{}", app.version)
            } else if item.checking {
                "Kontrolujem…".into()
            } else if item.available().is_some() {
                "Nainštalovať".into()
            } else if item.error.is_some() {
                "Skúsiť znova".into()
            } else {
                "Nedostupné".into()
            };
            let tip = if item.installed.is_some() {
                if item.spec.description.is_empty() {
                    format!("Spustiť {}", item.spec.name)
                } else {
                    format!("Spustiť {} · {}", item.spec.name, item.spec.description)
                }
            } else {
                format!("{} · Podrobnosti o inštalácii", item.spec.name)
            };
            let mut app = tile(n, item, &caption, tip, cx);
            if item.available().is_some() || item.busy {
                app = app.child(notification(n, item, cx));
            }
            grid = grid.child(app);
        }
        div()
            .id("desktop-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(grid)
    }

    fn status(&self, cx: &Context<Self>) -> Div {
        let (symbol, msg, color) = if self.checking() {
            ("refresh-cw", "Kontrolujem verzie…".into(), MUTED)
        } else if self.count() > 0 {
            (
                "circle-arrow-down",
                format!("Dostupné aktualizácie · {}", self.count()),
                MINT,
            )
        } else if self.items.iter().skip(1).any(|app| app.error.is_some()) {
            (
                "wifi-off",
                "Niektoré verzie sa nepodarilo overiť".into(),
                0xffce97,
            )
        } else if self
            .items
            .iter()
            .skip(1)
            .any(|i| i.installed.is_none() && i.available().is_some())
        {
            (
                "cloud-download",
                "Aplikácie sú pripravené na inštaláciu".into(),
                MINT,
            )
        } else if let Some(t) = self.checked {
            let ago = t.elapsed().as_secs() / 60;
            let info = if ago == 0 {
                "Kontrola prebehla práve teraz".into()
            } else {
                format!("Posledná kontrola pred {ago} min")
            };
            ("circle-check", info, MINT)
        } else {
            ("check", "Plocha je pripravená".into(), MUTED)
        };
        let me = &self.items[0];
        let (op, action, title, symbol_self) = if me.busy {
            (
                Op::Dismiss,
                "Sťahujem…",
                "Overujem novú verziu Collectora.".into(),
                "download",
            )
        } else if me.pending() {
            (
                Op::Restart,
                "Reštartovať Collector",
                "Otvoriť pripravenú verziu".into(),
                "refresh-cw",
            )
        } else if me.available().is_some() {
            (
                Op::Download(0),
                "Aktualizovať Collector",
                download_label(me),
                "arrow-down-to-line",
            )
        } else {
            (
                Op::CheckSelf,
                "Aktualizovať Collector",
                me.error
                    .clone()
                    .unwrap_or_else(|| "Skontrolovať novú verziu Collectora".into()),
                "refresh-cw",
            )
        };
        let highlight = me.pending() || me.available().is_some();
        let mut footer = h_flex()
            .flex_none()
            .h(px(61.))
            .px_5()
            .gap_2()
            .bg(rgba(0x061624ce))
            .border_t_1()
            .border_color(rgba(0xffffff19))
            .child(
                button("self-update", title, op, cx)
                    .px_3()
                    .h(px(35.))
                    .border_color(rgba(0xffffff2b))
                    .bg(rgba(0xffffff0d))
                    .when(highlight, |d| d.bg(rgb(MINT)).text_color(rgb(0x062335)))
                    .when(me.checking || me.busy, |d| d.child(Spinner::new().small()))
                    .when(!me.checking && !me.busy, |d| {
                        d.child(icon(symbol_self, 16.))
                    })
                    .child(label(action, 13.).font_semibold()),
            )
            .child(label(format!("v{}", current_version()), 12.).text_color(rgb(MUTED)));
        if let Some(prior) = me
            .installed
            .as_ref()
            .and_then(|i| i.previous.as_ref())
            .filter(|_| !me.busy)
        {
            footer = footer.child(
                button(
                    "self-rollback",
                    format!("Vrátiť Collector {prior}"),
                    Op::Rollback(0),
                    cx,
                )
                .size(px(32.))
                .child(icon("rotate-ccw", 16.)),
            );
        }
        footer.child(div().flex_1()).child(
            button(
                "status",
                "Zobraziť verzie aplikácií",
                Op::Page(Page::Updates),
                cx,
            )
            .h(px(33.))
            .px_2()
            .text_color(rgb(MUTED))
            .child(div().text_color(rgb(color)).child(icon(symbol, 15.)))
            .child(label(msg, 13.)),
        )
    }

    fn panel(&self, compact: bool, cx: &Context<Self>) -> impl IntoElement {
        let mut contents = v_flex().w_full().gap_1();
        for (n, item) in self.items.iter().enumerate().skip(1) {
            let mut row = h_flex()
                .w_full()
                .gap_4()
                .py(px(if compact { 6. } else { 16. }))
                .border_t_1()
                .border_color(rgba(0xffffff1b))
                .child(
                    h_flex()
                        .size(px(54.))
                        .flex_none()
                        .justify_center()
                        .child(app_icon(&item.spec.id, &item.spec.name, 54.)),
                );
            let status = if item.busy {
                "Sťahujem a overujem balík…".into()
            } else if item.checking {
                "Kontrolujem verziu…".into()
            } else if let Some(error) = &item.error {
                error.clone()
            } else if let Some(offer) = item.available() {
                let from = item
                    .installed
                    .as_ref()
                    .map(|a| format!("{}  →  ", a.version))
                    .unwrap_or_default();
                format!("{from}{}   ·   {:.1} MB", offer.version, offer.size_mb())
            } else if let Some(app) = &item.installed {
                if item.offer.is_some() {
                    format!("{}  ·  Aktuálna verzia", app.version)
                } else {
                    format!("{}  ·  Bez novšieho balíka", app.version)
                }
            } else {
                "Pre tento systém zatiaľ nie je vydaný balík.".into()
            };
            row = row.child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .gap_1()
                    .child(
                        label(item.spec.name.clone(), 16.)
                            .font_semibold()
                            .truncate(),
                    )
                    .child(label(status, 13.).text_color(rgb(if item.error.is_some() {
                        0xffc899
                    } else {
                        MUTED
                    })))
                    .when_some(timestamp(item), |d, time| {
                        d.child(
                            label(format!("{} {time}", item.date_label()), 12.)
                                .text_color(rgb(MUTED)),
                        )
                    }),
            );
            if item.busy {
                row = row.child(Spinner::new().color(rgb(MINT).into()));
            } else {
                if let Some(prior) = item.installed.as_ref().and_then(|i| i.previous.as_ref()) {
                    row = row.child(
                        button(
                            ("rollback", n),
                            format!("Vrátiť verziu {prior}"),
                            Op::Rollback(n),
                            cx,
                        )
                        .size(px(36.))
                        .child(icon("rotate-ccw", 17.)),
                    );
                }
                if item.available().is_some() {
                    row = row.child(
                        button(("download", n), download_label(item), Op::Download(n), cx)
                            .h(px(36.))
                            .px_3()
                            .bg(rgb(MINT))
                            .text_color(rgb(0x0c2b36))
                            .child(icon("arrow-down-to-line", 16.))
                            .child(
                                label(
                                    if item.installed.is_some() {
                                        "Aktualizovať"
                                    } else {
                                        "Nainštalovať"
                                    },
                                    14.,
                                )
                                .font_semibold(),
                            ),
                    );
                } else if item.installed.is_some() {
                    row = row.child(
                        button(("start", n), "Otvoriť aplikáciu", Op::Open(n), cx)
                            .h(px(36.))
                            .px_3()
                            .border_color(rgba(0xffffff36))
                            .child(label("Otvoriť", 14.)),
                    );
                }
            }
            contents = contents.child(row);
        }
        v_flex()
            .min_h_0()
            .flex_1()
            .mx(px(28.))
            .mb(px(24.))
            .p(px(if compact { 14. } else { 24. }))
            .rounded(px(20.))
            .border_1()
            .border_color(rgba(0xffffff2b))
            .bg(rgba(0x0b2031f5))
            .child(
                h_flex()
                    .flex_none()
                    .mb(px(if compact { 8. } else { 16. }))
                    .gap_3()
                    .child(label("Aktualizácie", 22.).font_semibold().flex_1())
                    .child(
                        button("refresh", "Skontrolovať aktualizácie", Op::Check, cx)
                            .h(px(34.))
                            .px_3()
                            .child(icon("refresh-cw", 15.))
                            .child(label("Skontrolovať", 13.)),
                    )
                    .child(
                        button("back", "Späť na plochu", Op::Page(Page::Desktop), cx)
                            .size(px(34.))
                            .child(icon("x", 20.)),
                    ),
            )
            .child(
                div()
                    .id("update-list")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(contents),
            )
    }
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = v_flex()
            .id("collector")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .text_color(white())
            .bg(rgb(0x0b2238))
            .overflow_hidden()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "escape" => this.action(Op::Page(Page::Desktop), window, cx),
                    "f5" => this.action(Op::Check, window, cx),
                    "tab" if ev.keystroke.modifiers.shift => window.focus_prev(cx),
                    "tab" => window.focus_next(cx),
                    _ => {}
                }
            }))
            .child(
                img("dusk.jpg")
                    .absolute()
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .when(
                window.viewport_size().height < px(600.) || self.items.len() > 3,
                |d| d.child(div().absolute().size_full().bg(rgba(0x02152852))),
            )
            .child(self.header(cx));
        if self.page == Page::Desktop {
            root = root.child(self.desktop(cx));
        } else {
            root = root.child(self.panel(window.viewport_size().height < px(560.), cx));
        }
        if let Some((text, failed)) = &self.notice {
            root = root.child(
                h_flex()
                    .flex_none()
                    .mx_6()
                    .mb_3()
                    .p_3()
                    .rounded(px(12.))
                    .bg(rgb(0x0b2433))
                    .gap_3()
                    .text_color(rgb(if *failed { 0xffc899 } else { MINT }))
                    .child(icon(if *failed { "circle-alert" } else { "check" }, 18.))
                    .child(label(text.clone(), 14.).flex_1())
                    .child(
                        button("dismiss", "Zavrieť oznámenie", Op::Dismiss, cx)
                            .size(px(26.))
                            .child(icon("x", 16.)),
                    ),
            );
        }
        root.child(self.status(cx))
    }
}
