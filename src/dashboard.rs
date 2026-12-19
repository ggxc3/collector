use crate::{
    catalog::{self, AppSpec, SELF_ID},
    github::{Github, Offer},
    store::{self, Installed, Store, current_version},
};

use anyhow::Context as _;
use gpui_kit::{AppContext, Context, FocusHandle, Window};
use std::path::Path;
use std::process::Child;
use std::time::{Duration, Instant};

#[derive(PartialEq, Copy, Clone)]
pub enum Page {
    Desktop,
    Updates,
    Versions(usize),
}

#[derive(Clone, Copy)]
pub enum Op {
    Page(Page),
    Back,
    Check,
    Open(usize),
    Run(usize, Work),
    FindPrevious(usize),
    CheckSelf,
    Restart,
    Dismiss,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Update,
    FetchPrevious,
    Switch,
    OpenOnce,
}

impl Work {
    pub fn progress(self) -> &'static str {
        match self {
            Self::Update | Self::FetchPrevious => "Sťahujem…",
            Self::Switch => "Prepínam…",
            Self::OpenOnce => "Otváram…",
        }
    }
}

#[derive(Default)]
pub enum History {
    #[default]
    Unknown,
    Checking,
    Available(Offer),
    Empty,
    Failed(String),
}

pub struct Item {
    pub spec: AppSpec,
    pub installed: Option<Installed>,
    pub offer: Option<Offer>,
    pub error: Option<String>,
    pub busy: Option<Work>,
    pub checking: bool,
    pub history: History,
}

impl Item {
    fn new(store: &Store, spec: AppSpec) -> Self {
        let installed = store.installed(&spec);
        let error = installed.as_ref().err().map(|e| e.to_string());
        Self {
            spec,
            installed: installed.unwrap_or_default(),
            offer: None,
            error,
            busy: None,
            checking: false,
            history: History::Unknown,
        }
    }

    pub fn available(&self) -> Option<&Offer> {
        self.offer.as_ref().filter(|o| {
            (self.spec.id != SELF_ID || o.version > current_version())
                && self
                    .installed
                    .as_ref()
                    .is_none_or(|i| o.version > *i.latest())
        })
    }

    pub fn using_previous(&self) -> bool {
        self.installed
            .as_ref()
            .is_some_and(Installed::using_previous)
    }

    pub fn date_label(&self) -> &'static str {
        if self.installed.as_ref().is_some_and(|i| i.bundled) {
            "Pribalené"
        } else {
            "Aktualizované"
        }
    }

    pub fn pending(&self) -> bool {
        self.spec.id == SELF_ID
            && self
                .installed
                .as_ref()
                .is_some_and(|i| i.version > current_version())
    }
}

pub struct Dashboard {
    pub store: Store,
    pub focus: FocusHandle,
    pub page: Page,
    pub return_page: Page,
    pub items: Vec<Item>,
    pub notice: Option<(String, bool)>,
    pub checked: Option<Instant>,
    show_self_check: bool,
}

fn wait_for_exit(mut child: Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

impl Dashboard {
    pub fn load(store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let specs = catalog::parse(catalog::BUILTINS).expect("built-in catalog");
        let items = std::iter::once(AppSpec::collector())
            .chain(specs)
            .map(|s| Item::new(&store, s))
            .collect();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            store,
            focus,
            page: Page::Desktop,
            return_page: Page::Updates,
            items,
            notice: None,
            checked: None,
            show_self_check: false,
        }
    }

    pub fn new(store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut dashboard = Self::load(store, window, cx);
        dashboard.refresh(cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        if this
                            .checked
                            .is_some_and(|t| t.elapsed() >= Duration::from_secs(3 * 3600))
                        {
                            this.refresh(cx);
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        dashboard
    }

    pub fn action(&mut self, op: Op, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        // A navigation or version action can remove the focused button.
        // Keep Escape, F5 and Tab working on the next view.
        if matches!(
            op,
            Op::Page(_) | Op::Back | Op::Run(..) | Op::FindPrevious(_)
        ) {
            window.focus(&self.focus, cx);
        }
        match op {
            Op::Dismiss => {}
            Op::Page(Page::Versions(n)) => {
                if n != 0 && self.items[n].installed.is_some() {
                    if !matches!(self.page, Page::Versions(_)) {
                        self.return_page = self.page;
                    }
                    self.page = Page::Versions(n);
                    if matches!(self.items[n].history, History::Unknown | History::Failed(_)) {
                        self.find_previous(n, cx);
                    }
                }
            }
            Op::Page(page) => self.page = page,
            Op::Back => {
                self.page = match self.page {
                    Page::Versions(_) => self.return_page,
                    _ => Page::Desktop,
                };
            }
            Op::Check => {
                self.refresh(cx);
                if let Page::Versions(n) = self.page {
                    self.find_previous(n, cx);
                }
            }
            Op::Open(n) => {
                if n == 0 || self.items[n].busy == Some(Work::Switch) {
                    return;
                }
                if let Some(installed) = &self.items[n].installed {
                    self.launch(&installed.exe.clone());
                } else if self.items[n].available().is_some() {
                    self.page = Page::Updates;
                } else {
                    self.page = Page::Updates;
                    if !self.checking() {
                        self.refresh(cx);
                    }
                }
            }
            Op::Run(n, work) => self.run(n, work, cx),
            Op::FindPrevious(n) => self.find_previous(n, cx),
            Op::CheckSelf => {
                self.show_self_check = true;
                self.check_one(0, cx);
            }
            Op::Restart => {
                if !self.items[0].pending() {
                    return;
                }
                if self.items.iter().any(|i| i.busy.is_some()) {
                    self.notice = Some(("Počkaj na dokončenie inštalácie.".into(), false));
                } else if let Err(e) = store::restart() {
                    self.notice = Some((e.to_string(), true));
                } else {
                    cx.quit();
                }
            }
        }
        cx.notify();
    }

    fn launch(&mut self, exe: &Path) {
        match store::launch(exe) {
            Ok(child) => wait_for_exit(child),
            Err(e) => self.notice = Some((e.to_string(), true)),
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.checking() {
            return;
        }
        self.checked = Some(Instant::now());
        for index in 0..self.items.len() {
            self.check_one(index, cx);
        }
    }

    fn check_one(&mut self, index: usize, cx: &mut Context<Self>) {
        let item = &mut self.items[index];
        if item.checking || item.busy.is_some() {
            return;
        }
        item.checking = true;
        let spec = item.spec.clone();
        cx.spawn(async move |this, cx| {
            let checked = cx
                .background_spawn(async move { Github::new()?.check(&spec) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let item = &mut this.items[index];
                item.checking = false;
                match checked {
                    Ok(offer) => {
                        item.offer = offer;
                        item.error = None;
                    }
                    Err(e) => {
                        item.error = Some(e.to_string());
                    }
                }
                if index == 0 && this.show_self_check {
                    this.show_self_check = false;
                    this.notice = Some(if let Some(e) = &item.error {
                        (e.clone(), true)
                    } else if let Some(offer) = item.available() {
                        let version = &offer.version;
                        (format!("Collector {version} je k dispozícii. Aktualizáciu spustíš tlačidlom vľavo dole."), false)
                    } else {
                        ("Používaš aktuálnu verziu Collectora.".into(), false)
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn find_previous(&mut self, index: usize, cx: &mut Context<Self>) {
        let item = &mut self.items[index];
        let Some(app) = &item.installed else { return };
        if index == 0
            || app.other.is_some()
            || item.busy.is_some()
            || matches!(item.history, History::Checking)
        {
            return;
        }
        let spec = item.spec.clone();
        let before = app.version.clone();
        item.history = History::Checking;
        cx.spawn(async move |this, cx| {
            let (before, result) = cx
                .background_spawn(async move {
                    let result = Github::new().and_then(|github| github.previous(&spec, &before));
                    (before, result)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let item = &mut this.items[index];
                if item
                    .installed
                    .as_ref()
                    .is_some_and(|app| app.version == before && app.other.is_none())
                {
                    item.history = match result {
                        Ok(Some(offer)) => History::Available(offer),
                        Ok(None) => History::Empty,
                        Err(err) => History::Failed(err.to_string()),
                    };
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn run(&mut self, index: usize, work: Work, cx: &mut Context<Self>) {
        let item = &mut self.items[index];
        if item.busy.is_some() || (item.spec.id == SELF_ID && work != Work::Update) {
            return;
        }
        let installed = item.installed.clone();
        let offer = match work {
            Work::Update => {
                let Some(offer) = item.available() else {
                    return;
                };
                Some(offer.clone())
            }
            Work::FetchPrevious => match &item.history {
                History::Available(offer) => Some(offer.clone()),
                _ => return,
            },
            Work::Switch | Work::OpenOnce => None,
        };
        let spec = item.spec.clone();
        let store = self.store.clone();
        item.busy = Some(work);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let app = || installed.as_ref().context("Chýba nainštalovaná aplikácia.");
                    let package = || offer.as_ref().context("Balík už nie je k dispozícii.");
                    match work {
                        Work::Update => store.install(&spec, package()?).map(Some),
                        Work::FetchPrevious => store
                            .fetch_previous(&spec, package()?, &app()?.version)
                            .map(Some),
                        Work::Switch => store.switch(&spec, app()?).map(Some),
                        Work::OpenOnce => {
                            wait_for_exit(store.open_once(&spec, app()?)?);
                            Ok(None)
                        }
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let item = &mut this.items[index];
                item.busy = None;
                match result {
                    Ok(Some(installed)) => {
                        let version = &installed.version;
                        let name = &item.spec.name;
                        if index == 0 {
                            this.notice = Some((
                                format!("Collector v{version} sa otvorí po reštarte."),
                                false,
                            ));
                        } else if this.page != Page::Versions(index) {
                            let text = if work == Work::FetchPrevious {
                                format!(
                                    "Staršia verzia aplikácie {name} je pripravená na porovnanie."
                                )
                            } else {
                                format!("{name} sa bude spúšťať vo verzii {version}.")
                            };
                            this.notice = Some((text, false));
                        }
                        item.installed = Some(installed);
                        item.history = History::Unknown;
                        if work == Work::Update {
                            item.error = None;
                        }
                    }
                    Ok(None) => {
                        if let Some(app) = &item.installed
                            && let Some(other) = &app.other
                        {
                            this.notice = Some((
                                format!("Spustená v{other}. Aktívna zostáva v{}.", app.version),
                                false,
                            ));
                        }
                    }
                    Err(e) => {
                        if let Ok(actual) = this.store.installed(&item.spec) {
                            if actual.is_none() && this.page == Page::Versions(index) {
                                this.page = this.return_page;
                            }
                            if actual.as_ref().map(|a| &a.version)
                                != item.installed.as_ref().map(|a| &a.version)
                                || work == Work::Switch
                                || work == Work::OpenOnce
                            {
                                item.history = History::Unknown;
                            }
                            item.installed = actual;
                        }
                        this.notice = Some((e.to_string(), true));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn checking(&self) -> bool {
        self.items.iter().any(|item| item.checking)
    }

    pub fn count(&self) -> usize {
        self.items
            .iter()
            .skip(1)
            .filter(|i| i.installed.is_some() && i.available().is_some())
            .count()
    }
}
