use super::*;
use semver::Version;

fn version_row(
    n: usize,
    item: &Item,
    version: &Version,
    older: bool,
    cx: &Context<Dashboard>,
) -> Div {
    let active = item
        .installed
        .as_ref()
        .is_some_and(|app| &app.version == version);
    let subtitle = if older {
        "Predchádzajúca verzia"
    } else {
        "Najnovšia v počítači"
    };
    let tint = if active { MINT } else { MUTED };
    let title = h_flex()
        .gap_2()
        .child(label(format!("v{version}"), 16.).font_semibold().truncate())
        .when(active, |d| {
            d.child(
                label("Aktívna", 11.5)
                    .font_semibold()
                    .flex_none()
                    .rounded_full()
                    .px_2()
                    .py(px(2.))
                    .bg(rgba(0x74ffce20))
                    .text_color(rgb(MINT)),
            )
        });
    let row = h_flex()
        .w_full()
        .flex_none()
        .gap_3()
        .rounded(px(12.))
        .border_1()
        .border_color(rgba(if active { 0x94f8dc65 } else { 0xffffff21 }))
        .bg(rgba(if active { 0x5eefca10 } else { 0xffffff07 }))
        .p_3()
        .child(
            h_flex()
                .size(px(34.))
                .flex_none()
                .justify_center()
                .rounded_full()
                .text_color(rgb(tint))
                .bg(rgba(if active { 0x94f8dc17 } else { 0xffffff0e }))
                .child(icon(
                    if active {
                        "circle-check"
                    } else if older {
                        "clock-arrow-down"
                    } else {
                        "clock-arrow-up"
                    },
                    19.,
                )),
        )
        .child(
            v_flex()
                .min_w_0()
                .flex_1()
                .gap_0p5()
                .child(title)
                .child(label(subtitle, 12.5).text_color(rgb(MUTED))),
        );
    if let Some(work) = item.busy {
        let show_progress = if work == Work::Update {
            active
        } else {
            !active
        };
        return row.when(show_progress, |d| {
            d.child(Spinner::new().small())
                .child(label(work.progress(), 13.))
        });
    }
    if active {
        return row.child(
            button(
                ("open-active", n),
                format!("Otvoriť v{version}"),
                Op::Open(n),
                cx,
            )
            .h(px(33.))
            .px_3()
            .border_color(rgba(0xffffff2a))
            .bg(rgba(0xffffff08))
            .child(icon("play", 14.))
            .child(label("Otvoriť", 13.).font_medium()),
        );
    }
    if let History::Available(offer) = &item.history
        && item.installed.as_ref().is_some_and(|v| v.other.is_none())
    {
        return row.child(
            button(
                ("fetch-previous", n),
                format!("Stiahnuť v{version} bez zmeny aktívnej verzie"),
                Op::Run(n, Work::FetchPrevious),
                cx,
            )
            .h(px(33.))
            .px_3()
            .bg(rgb(MINT))
            .text_color(rgb(0x0c2b36))
            .child(icon("arrow-down-to-line", 15.))
            .child(label(format!("Stiahnuť · {}", package_size(offer)), 13.).font_semibold()),
        );
    }
    row.child(
        button(
            ("open-once", n),
            format!("Otvoriť v{version} bez zmeny aktívnej verzie"),
            Op::Run(n, Work::OpenOnce),
            cx,
        )
        .h(px(33.))
        .px_3()
        .border_color(rgba(0xffffff2a))
        .bg(rgba(0xffffff08))
        .child(icon("play", 14.))
        .child(label("Otvoriť raz", 13.).font_medium()),
    )
    .child(
        button(
            ("switch-version", n),
            format!("Pri ďalšom spustení použiť v{version}"),
            Op::Run(n, Work::Switch),
            cx,
        )
        .h(px(33.))
        .px_3()
        .bg(rgb(MINT))
        .text_color(rgb(0x0c2b36))
        .child(icon(
            if older {
                "arrow-left-right"
            } else {
                "rotate-cw"
            },
            15.,
        ))
        .child(label(if older { "Prepnúť" } else { "Vrátiť sa" }, 13.).font_semibold()),
    )
}

fn history_row(n: usize, item: &Item, cx: &Context<Dashboard>) -> Div {
    let (text, loading) = match &item.history {
        History::Available(offer) => return version_row(n, item, &offer.version, true, cx),
        History::Checking => ("Hľadám predchádzajúcu verziu…", true),
        History::Empty => ("Staršia verzia zatiaľ nie je k dispozícii.", false),
        History::Failed(error) => (error.as_str(), false),
        History::Unknown => ("Vyhľadať staršiu verziu na GitHube", false),
    };
    h_flex()
        .w_full()
        .flex_none()
        .min_h(px(68.))
        .gap_3()
        .px_3()
        .py_2()
        .text_color(rgb(MUTED))
        .when(loading, |d| d.child(Spinner::new().small()))
        .when(!loading, |d| d.child(icon("clock-arrow-down", 19.)))
        .child(label(text.to_owned(), 13.).min_w_0().flex_1())
        .when(!loading && item.busy.is_none(), |d| {
            d.child(
                button(
                    ("find-previous", n),
                    "Skontrolovať staršie vydania",
                    Op::FindPrevious(n),
                    cx,
                )
                .h(px(32.))
                .px_2()
                .child(icon("refresh-cw", 14.))
                .child(label(
                    if matches!(item.history, History::Failed(_)) {
                        "Skúsiť znova"
                    } else {
                        "Skontrolovať"
                    },
                    13.,
                )),
            )
        })
}

impl Dashboard {
    pub(super) fn version_panel(&self, n: usize, compact: bool, cx: &Context<Self>) -> Div {
        let item = &self.items[n];
        let Some(app) = &item.installed else {
            return div();
        };
        let older = if let Some(other) = &app.other {
            version_row(n, item, other.min(&app.version), true, cx)
        } else {
            history_row(n, item, cx)
        };
        let hint = if app.other.is_some() {
            "Prepnutie platí od ďalšieho spustenia. Súbory a nastavenia sa nevracajú späť."
        } else if matches!(item.history, History::Available(_)) {
            "Stiahnutie staršej verzie nezmení aktívnu verziu."
        } else {
            "Pri najbližšej aktualizácii si Collector ponechá aj terajšiu verziu."
        };
        let content = v_flex()
            .gap_2()
            .w_full()
            .child(version_row(n, item, app.latest(), false, cx))
            .child(older)
            .child(
                h_flex()
                    .mt_1p5()
                    .px_1()
                    .gap_2()
                    .text_color(rgb(MUTED))
                    .child(icon("info", 14.))
                    .child(label(hint, 12.5).flex_1()),
            );
        let sheet = v_flex()
            .min_h_0()
            .w_full()
            .max_w(px(654.))
            .max_h_full()
            .p(px(if compact { 14. } else { 18. }))
            .gap(px(if compact { 12. } else { 16. }))
            .rounded(px(17.))
            .border_1()
            .border_color(rgba(0xc6f3ff32))
            .shadow_lg()
            .bg(rgba(0x0b2031f5))
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .child(
                        button("versions-back", "Späť", Op::Back, cx)
                            .size(px(30.))
                            .child(icon("chevron-left", 19.)),
                    )
                    .child(app_icon(&item.spec.id, &item.spec.name, 40.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                label(item.spec.name.clone(), 17.)
                                    .font_semibold()
                                    .truncate(),
                            )
                            .child(label("Verzie aplikácie", 12.5).text_color(rgb(MUTED))),
                    )
                    .child(
                        button(
                            "versions-close",
                            "Späť na plochu",
                            Op::Page(Page::Desktop),
                            cx,
                        )
                        .size(px(30.))
                        .child(icon("x", 17.)),
                    ),
            )
            .child(
                div()
                    .id("versions-list")
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content),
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
