mod versions;

use crate::dashboard::{Dashboard, History, Item, Op, Page, Work};
use crate::store::current_version;
use gpui_kit::{
    component::{Sizable, StyledExt, h_flex, spinner::Spinner, tooltip::Tooltip, v_flex},
    prelude::*,
    *,
};

const MINT: u32 = 0x94f8dc;
const AMBER: u32 = 0xffce97;
const MUTED: u32 = 0xb9cddd;
const TILE_WIDTH: f32 = 144.;
const TILE_HEIGHT: f32 = 132.;
const GRID_GAP: f32 = 4.;
const GRID_PADDING: f32 = 16.;
const APP_ICON: f32 = 64.;
const BADGE: f32 = 28.;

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
    let primary = matches!(
        op,
        Op::Run(_, Work::Update | Work::FetchPrevious) | Op::Run(1.., Work::Switch) | Op::Restart
    );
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
        .rounded(px(9.))
        .border_1()
        .border_color(transparent_black())
        .hover(|d| match op {
            _ if primary => d.bg(white()),
            Op::Open(_) => d.bg(rgba(0xa6e2ff1e)).border_color(rgba(0xddf5ff42)),
            _ => d.bg(rgba(0xffffff1c)),
        })
        .active(|d| {
            if primary {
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
            let initials = h_flex()
                .justify_center()
                .size(px(side * 0.88))
                .rounded(px(side * 0.22))
                .bg(rgb(colors[slot]))
                .border_1()
                .border_color(rgba(0xffffff44))
                .text_size(px(side * 0.38))
                .font_semibold()
                .child(name.chars().take(2).collect::<String>().to_uppercase());
            return h_flex()
                .size(px(side))
                .justify_center()
                .child(initials)
                .into_any_element();
        }
    };
    img(path)
        .size(px(side))
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}

fn package_size(offer: &crate::github::Offer) -> String {
    format!("{:.1} MB", offer.size_mb()).replace('.', ",")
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
        "{verb} {} · {} ({})",
        item.spec.name,
        offer.version,
        package_size(offer)
    )
}

fn notification(n: usize, item: &Item, cx: &Context<Dashboard>) -> AnyElement {
    let (id, name, work, symbol, fill) = if let Some(app) = &item.installed
        && app.using_previous()
        && item.available().is_none()
    {
        (
            "restore",
            format!("Späť na v{}", app.latest()),
            Work::Switch,
            "clock-arrow-up",
            AMBER,
        )
    } else if item.installed.is_some() {
        (
            "badge",
            download_label(item),
            Work::Update,
            "arrow-down-to-line",
            MINT,
        )
    } else {
        (
            "badge",
            download_label(item),
            Work::Update,
            "cloud-download",
            0xe0f3ff,
        )
    };
    let mut badge = button((id, n), name, Op::Run(n, work), cx)
        .size(px(BADGE))
        .rounded_full()
        .bg(rgb(fill))
        .text_color(rgb(0x062335))
        .border_2()
        .border_color(rgb(0x15344a))
        .shadow_sm();
    badge = if item.busy.is_some() {
        badge.child(Spinner::new().small())
    } else {
        badge.child(icon(symbol, 15.))
    };
    div()
        .absolute()
        .top(px(6.))
        .right(px((TILE_WIDTH - APP_ICON - BADGE) / 2. + 4.))
        .child(badge)
        .into_any_element()
}

/// Slovak uses the instrumental case after "pred". Round down to a whole unit.
fn elapsed_label(seconds: u64) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let (value, one, many) = if seconds < MINUTE {
        return "práve teraz".into();
    } else if seconds < HOUR {
        (seconds / MINUTE, "minútou", "minútami")
    } else if seconds < DAY {
        (seconds / HOUR, "hodinou", "hodinami")
    } else {
        (seconds / DAY, "dňom", "dňami")
    };
    if value == 1 {
        format!("pred {one}")
    } else {
        format!("pred {value} {many}")
    }
}

struct UpdateTime {
    relative: String,
    detail: String,
}

impl UpdateTime {
    fn for_item(item: &Item, now: i64) -> Option<Self> {
        let stamp = item.installed.as_ref()?.updated_at?;
        let local = jiff::Timestamp::from_second(stamp)
            .ok()?
            .to_zoned_datetime(jiff::tz::TimeZone::system());
        Some(Self {
            relative: elapsed_label(now.saturating_sub(stamp).max(0) as u64),
            detail: format!(
                "{} {}",
                item.date_label(),
                local.strftime("%d. %m. %Y · %H:%M")
            ),
        })
    }
}

fn tile(index: usize, item: &Item, now: i64, cx: &Context<Dashboard>) -> Div {
    let name = &item.spec.name;
    let time = UpdateTime::for_item(item, now);
    let mut tip = if let Some(app) = &item.installed {
        let mut text = format!("Spustiť {name} v{}", app.version);
        if !item.spec.description.is_empty() {
            text.push_str(&format!(" · {}", item.spec.description));
        }
        text
    } else {
        format!("{name} · Podrobnosti o inštalácii")
    };
    if let Some(time) = &time {
        tip.push_str(&format!(" • {}", time.detail));
    }
    let show_clock = time.is_some() && item.busy.is_none();
    let caption = if let Some(work) = item.busy {
        work.progress().into()
    } else if let Some(time) = time {
        time.relative
    } else if item.installed.is_some() {
        "Otvoriť".into()
    } else if item.checking {
        "Kontrolujem…".into()
    } else if item.available().is_some() {
        "Nainštalovať".into()
    } else if item.error.is_some() {
        "Skúsiť znova".into()
    } else {
        "Nedostupné".into()
    };
    let action = button(("tile", index), tip, Op::Open(index), cx)
        .flex_col()
        .justify_start()
        .pt(px(12.))
        .gap_0()
        .size_full()
        .rounded(px(15.))
        .child(app_icon(&item.spec.id, name, APP_ICON))
        .child(
            h_flex()
                .mt(px(6.))
                .gap_1p5()
                .max_w(px(TILE_WIDTH - 10.))
                .child(
                    label(name.to_owned(), 14.)
                        .font_semibold()
                        .min_w_0()
                        .truncate(),
                )
                .when_some(item.installed.as_ref(), |d, app| {
                    d.child(
                        button(
                            ("tile-versions", index),
                            format!("Verzie aplikácie {name}"),
                            Op::Page(Page::Versions(index)),
                            cx,
                        )
                        .text_color(rgb(if item.using_previous() {
                            AMBER
                        } else {
                            0xc8ddea
                        }))
                        .px_1()
                        .h(px(18.))
                        .rounded(px(5.))
                        .bg(rgba(if item.using_previous() {
                            0xffb96523
                        } else {
                            0xccecff16
                        }))
                        .child(
                            label(format!("v{}", app.version), 10.5)
                                .max_w(px(45.))
                                .truncate(),
                        ),
                    )
                }),
        )
        .child(
            h_flex()
                .mt(px(3.))
                .gap_1()
                .text_color(rgb(0xd0e2ef))
                .when(show_clock, |d| d.child(icon("clock", 11.)))
                .child(label(caption, 11.5).max_w(px(TILE_WIDTH - 23.)).truncate()),
        );
    div()
        .relative()
        .flex_none()
        .w(px(TILE_WIDTH))
        .h(px(TILE_HEIGHT))
        .child(action)
        .when(
            item.available().is_some() || item.busy.is_some() || item.using_previous(),
            |d| d.child(notification(index, item, cx)),
        )
}

fn update_row(n: usize, item: &Item, now: i64, compact: bool, cx: &Context<Dashboard>) -> Div {
    let time = UpdateTime::for_item(item, now);
    let offer = item.available();
    let title = h_flex()
        .gap_2()
        .min_w_0()
        .child(
            label(item.spec.name.clone(), 15.)
                .min_w_0()
                .font_semibold()
                .truncate(),
        )
        .when_some(item.installed.as_ref(), |d, app| {
            d.child(
                label(format!("v{}", app.version), 12.)
                    .text_color(rgb(if item.using_previous() { AMBER } else { MUTED }))
                    .flex_none(),
            )
        })
        .when_some(offer, |d, update| {
            d.when(item.installed.is_some(), |d| {
                d.child(label("→", 12.).text_color(rgb(MUTED)))
            })
            .child(
                label(format!("v{}", update.version), 12.)
                    .text_color(rgb(MINT))
                    .font_medium()
                    .flex_none(),
            )
        });
    let note = if let Some(work) = item.busy {
        Some(work.progress().to_string())
    } else if item.checking {
        Some("Kontrolujem verziu…".to_string())
    } else if let Some(error) = &item.error {
        Some(error.clone())
    } else if item.installed.is_none() && offer.is_none() {
        Some("Pre tento systém zatiaľ nie je vydaný balík.".to_string())
    } else {
        None
    };
    let mut description = time
        .as_ref()
        .map(|t| format!("{} {}", item.date_label(), t.relative))
        .unwrap_or_default();
    if let Some(offer) = offer {
        if description.is_empty() {
            description.push_str("Na stiahnutie");
        }
        description.push_str(&format!("  ·  {}", package_size(offer)));
    } else if description.is_empty() && item.installed.is_some() {
        description.push_str("Nainštalované");
    }
    if item.using_previous() {
        description.insert_str(0, "Staršia verzia  ·  ");
    }
    let mut row = h_flex()
        .w_full()
        .flex_none()
        .gap_3()
        .py(px(if compact { 10. } else { 14. }))
        .border_t_1()
        .border_color(rgba(0xffffff1b))
        .child(
            h_flex()
                .size(px(44.))
                .flex_none()
                .justify_center()
                .child(app_icon(&item.spec.id, &item.spec.name, 44.)),
        )
        .child(
            v_flex()
                .min_w_0()
                .flex_1()
                .gap_1()
                .child(title)
                .when(!description.is_empty(), |d| {
                    d.child(
                        label(description, 12.)
                            .text_color(rgb(MUTED))
                            .id(("age", n))
                            .when_some(time, |d, t| {
                                d.tooltip(move |window, cx| {
                                    Tooltip::new(t.detail.clone()).build(window, cx)
                                })
                            }),
                    )
                })
                .when_some(note, |d, text| {
                    d.child(label(text, 12.).text_color(rgb(if item.error.is_some() {
                        0xffc899
                    } else {
                        MUTED
                    })))
                }),
        );
    if item.busy.is_some() {
        row = row.child(Spinner::new().color(rgb(MINT).into()));
    } else {
        if item.installed.is_some() {
            row = row.child(
                button(
                    ("versions", n),
                    format!("Verzie aplikácie {}", item.spec.name),
                    Op::Page(Page::Versions(n)),
                    cx,
                )
                .h(px(32.))
                .px_2()
                .gap_1p5()
                .text_color(rgb(if item.using_previous() {
                    AMBER
                } else {
                    0xd8e9f4
                }))
                .child(icon("clock-arrow-down", 16.))
                .child(label("Verzie", 13.).font_medium()),
            );
        }
        if item.available().is_some() {
            row = row.child(
                button(
                    ("download", n),
                    download_label(item),
                    Op::Run(n, Work::Update),
                    cx,
                )
                .h(px(32.))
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
                        13.,
                    )
                    .font_semibold(),
                ),
            );
        } else if item.installed.is_some() {
            row = row.child(
                button(("start", n), "Otvoriť aplikáciu", Op::Open(n), cx)
                    .h(px(32.))
                    .px_3()
                    .border_color(rgba(0xffffff2a))
                    .bg(rgba(0xffffff08))
                    .child(label("Otvoriť", 13.)),
            );
        }
    }
    row
}

impl Dashboard {
    fn header(&self, cx: &Context<Self>) -> Div {
        let count = self.count();
        let mut tabs = h_flex()
            .rounded(px(12.))
            .p(px(3.))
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
            let active = self.page == page
                || (page == Page::Updates && matches!(self.page, Page::Versions(_)));
            tabs = tabs.child(
                button(id, title, Op::Page(page), cx)
                    .px_3()
                    .gap_1p5()
                    .h(px(31.))
                    .text_color(rgb(if active { 0xffffff } else { MUTED }))
                    .when(active, |d| {
                        d.bg(rgba(0xbbfffb1b)).border_color(rgba(0xcdfff926))
                    })
                    .child(
                        div()
                            .when(active, |d| d.text_color(rgb(MINT)))
                            .child(icon(symbol, 15.)),
                    )
                    .child(label(title, 13.).font_medium())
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
            .px(px(22.))
            .h(px(72.))
            .gap_3()
            .child(
                h_flex()
                    .flex_1()
                    .gap_2()
                    .child(app_icon("collector", "Collector", 34.))
                    .child(label("Collector", 19.).font_semibold()),
            )
            .child(tabs)
    }

    fn desktop(&self, cx: &Context<Self>) -> impl IntoElement {
        let now = jiff::Timestamp::now().as_second();
        let mut grid = div()
            .flex()
            .flex_wrap()
            .gap(px(GRID_GAP))
            .w_full()
            .p(px(GRID_PADDING))
            .pt(px(8.));
        for (n, item) in self.items.iter().enumerate().skip(1) {
            grid = grid.child(tile(n, item, now, cx));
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
            let info = format!("Skontrolované {}", elapsed_label(t.elapsed().as_secs()));
            ("circle-check", info, MINT)
        } else {
            ("check", "Plocha je pripravená".into(), MUTED)
        };
        let me = &self.items[0];
        let (op, action, title, symbol_self) = if let Some(work) = me.busy {
            (
                Op::Dismiss,
                work.progress(),
                "Overujem verziu Collectora.".into(),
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
                Op::Run(0, Work::Update),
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
            .h(px(52.))
            .px_5()
            .gap_2()
            .bg(rgba(0x061624ce))
            .border_t_1()
            .border_color(rgba(0xffffff19))
            .child(
                button("self-update", title, op, cx)
                    .px_3()
                    .h(px(32.))
                    .border_color(rgba(0xffffff2b))
                    .bg(rgba(0xffffff0d))
                    .when(highlight, |d| d.bg(rgb(MINT)).text_color(rgb(0x062335)))
                    .when(me.checking || me.busy.is_some(), |d| {
                        d.child(Spinner::new().small())
                    })
                    .when(!me.checking && me.busy.is_none(), |d| {
                        d.child(icon(symbol_self, 16.))
                    })
                    .child(label(action, 13.).font_semibold()),
            )
            .child(label(format!("v{}", current_version()), 12.).text_color(rgb(MUTED)));
        if let Some(prior) = me
            .installed
            .as_ref()
            .and_then(|i| i.other.as_ref())
            .filter(|_| me.busy.is_none())
        {
            footer = footer.child(
                button(
                    "self-rollback",
                    format!("Prepnúť na Collector v{prior}"),
                    Op::Run(0, Work::Switch),
                    cx,
                )
                .size(px(32.))
                .child(icon(
                    if me.using_previous() {
                        "rotate-cw"
                    } else {
                        "rotate-ccw"
                    },
                    16.,
                )),
            );
        }
        footer.child(div().flex_1()).child(
            button(
                "status",
                "Zobraziť verzie aplikácií",
                Op::Page(Page::Updates),
                cx,
            )
            .h(px(31.))
            .px_2()
            .text_color(rgb(MUTED))
            .child(div().text_color(rgb(color)).child(icon(symbol, 15.)))
            .child(label(msg, 12.5)),
        )
    }

    fn panel(&self, compact: bool, cx: &Context<Self>) -> impl IntoElement {
        let now = jiff::Timestamp::now().as_second();
        let mut contents = v_flex().w_full();
        for (n, item) in self.items.iter().enumerate().skip(1) {
            contents = contents.child(update_row(n, item, now, compact, cx));
        }
        let sheet = v_flex()
            .min_h_0()
            .w_full()
            .max_w(px(710.))
            .max_h_full()
            .px(px(if compact { 14. } else { 20. }))
            .pt(px(12.))
            .pb(px(6.))
            .rounded(px(17.))
            .border_1()
            .border_color(rgba(0xc6f3ff32))
            .shadow_lg()
            .bg(rgba(0x0b2031ed))
            .child(
                h_flex()
                    .flex_none()
                    .mb(px(12.))
                    .gap_2()
                    .child(label("Aktualizácie", 17.).font_semibold().flex_1())
                    .child(
                        button("refresh", "Skontrolovať aktualizácie", Op::Check, cx)
                            .h(px(31.))
                            .px_2()
                            .when(self.checking(), |d| d.child(Spinner::new().small()))
                            .when(!self.checking(), |d| d.child(icon("refresh-cw", 14.)))
                            .child(label("Skontrolovať", 13.)),
                    )
                    .child(
                        button("back", "Späť na plochu", Op::Page(Page::Desktop), cx)
                            .size(px(30.))
                            .child(icon("x", 17.)),
                    ),
            )
            .child(
                div()
                    .id("update-list")
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(contents),
            );
        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .mx(px(22.))
            .mb(px(16.))
            .child(sheet)
    }
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let apps = self.items.len().saturating_sub(1);
        let row_width = 2. * GRID_PADDING + apps as f32 * (TILE_WIDTH + GRID_GAP) - GRID_GAP;
        // Keep labels readable when a second row reaches the light horizon.
        let shade = if self.page == Page::Desktop && px(row_width) > viewport.width {
            Some(0x021528a6)
        } else if viewport.height < px(600.) || apps > 2 {
            Some(0x02152852)
        } else {
            None
        };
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
                    "escape" => this.action(Op::Back, window, cx),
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
            .when_some(shade, |d, tint| {
                d.child(div().absolute().size_full().bg(rgba(tint)))
            })
            .child(self.header(cx));
        let compact = viewport.height < px(560.);
        root = match self.page {
            Page::Desktop => root.child(self.desktop(cx)),
            Page::Updates => root.child(self.panel(compact, cx)),
            Page::Versions(n) => root.child(self.version_panel(n, compact, cx)),
        };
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

#[cfg(test)]
mod tests {
    use super::{Item, UpdateTime, current_version, elapsed_label};

    #[test]
    fn time_uses_whole_minutes_hours_and_days_in_slovak() {
        for (elapsed, label) in [
            (0, "práve teraz"),
            (59, "práve teraz"),
            (60, "pred minútou"),
            (119, "pred minútou"),
            (120, "pred 2 minútami"),
            (3599, "pred 59 minútami"),
            (3600, "pred hodinou"),
            (7199, "pred hodinou"),
            (7200, "pred 2 hodinami"),
            (86399, "pred 23 hodinami"),
            (86400, "pred dňom"),
            (172800, "pred 2 dňami"),
            (365 * 86400, "pred 365 dňami"),
        ] {
            assert_eq!(elapsed_label(elapsed), label);
        }
    }

    #[test]
    fn refresh_changes_the_label_without_changing_the_timestamp() {
        let mut item = Item {
            spec: crate::catalog::AppSpec::collector(),
            installed: Some(crate::store::Installed {
                version: current_version(),
                exe: "fixture".into(),
                other: None,
                updated_at: Some(1_730_000_000),
                bundled: false,
            }),
            offer: None,
            error: None,
            busy: None,
            history: Default::default(),
            checking: false,
        };
        let first = UpdateTime::for_item(&item, 1_729_999_900).unwrap();
        let after = UpdateTime::for_item(&item, 1_730_000_180).unwrap();
        assert_eq!(first.relative, "práve teraz");
        assert_eq!(after.relative, "pred 3 minútami");
        assert_eq!(first.detail, after.detail);
        item.installed.as_mut().unwrap().updated_at = None;
        assert!(UpdateTime::for_item(&item, 1_730_000_180).is_none());
    }
}
