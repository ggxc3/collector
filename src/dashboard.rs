use crate::{
    catalog::{self, AppSpec, SELF_ID},
    github::{Github, Offer},
    store::{self, Installed, Store, current_version},
};

use gpui_kit::{AppContext, Context, FocusHandle, Window};
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(PartialEq, Copy, Clone)]
pub enum Page {
    Desktop,
    Updates,
}

#[derive(Clone, Copy)]
pub enum Op {
    Page(Page),
    Check,
    Open(usize),
    Download(usize),
    Rollback(usize),
    CheckSelf,
    Restart,
    Dismiss,
}

pub struct Item {
    pub spec: AppSpec,
    pub installed: Option<Installed>,
    pub offer: Option<Offer>,
    pub error: Option<String>,
    pub busy: bool,
    pub checking: bool,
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
            busy: false,
            checking: false,
        }
    }

    pub fn available(&self) -> Option<&Offer> {
        self.offer.as_ref().filter(|o| {
            self.installed
                .as_ref()
                .is_none_or(|i| o.version > i.version)
        })
    }

    pub fn date_label(&self) -> &'static str {
        if self.installed.as_ref().is_some_and(|i| i.bundled) {
            "V balíku od"
        } else {
            "Aktualizované"
        }
    }

    pub fn pending(&self) -> bool {
        self.spec.id == SELF_ID
            && self
                .installed
                .as_ref()
                .is_some_and(|i| i.version != current_version())
    }
}

pub struct Dashboard {
    pub store: Store,
    pub focus: FocusHandle,
    pub page: Page,
    pub items: Vec<Item>,
    pub notice: Option<(String, bool)>,
    pub checked: Option<Instant>,
    show_self_check: bool,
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

    pub fn action(&mut self, op: Op, _window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        match op {
            Op::Dismiss => {}
            Op::Page(page) => self.page = page,
            Op::Check => self.refresh(cx),
            Op::Open(n) => {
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
            Op::Download(n) => self.download(n, cx),
            Op::Rollback(n) => {
                let item = &mut self.items[n];
                if !item.busy {
                    match self.store.rollback(&item.spec) {
                        Ok(installed) => {
                            item.installed = installed;
                            self.notice = Some((
                                if n == 0 {
                                    "Pôvodná verzia sa otvorí po reštarte Collectora."
                                } else {
                                    "Predchádzajúca verzia je pripravená."
                                }
                                .into(),
                                false,
                            ));
                        }
                        Err(e) => self.notice = Some((e.to_string(), true)),
                    }
                }
            }
            Op::CheckSelf => {
                self.show_self_check = true;
                self.check_one(0, cx);
            }
            Op::Restart => {
                if self.items.iter().any(|i| i.busy) {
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
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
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
        if item.checking || item.busy {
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

    fn download(&mut self, index: usize, cx: &mut Context<Self>) {
        let item = &mut self.items[index];
        if item.busy {
            return;
        }
        let Some(offer) = item.available().cloned() else {
            return;
        };
        item.busy = true;
        let spec = item.spec.clone();
        let store = self.store.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { store.install(&spec, &offer) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let item = &mut this.items[index];
                item.busy = false;
                match result {
                    Ok(installed) => {
                        let message = if index == 0 {
                            format!(
                                "Collector {} je pripravený. Otvorí sa pri ďalšom spustení.",
                                installed.version
                            )
                        } else {
                            format!(
                                "{} {} je pripravený na spustenie.",
                                item.spec.name, installed.version
                            )
                        };
                        item.installed = Some(installed);
                        item.error = None;
                        this.notice = Some((message, false));
                    }
                    Err(e) => this.notice = Some((e.to_string(), true)),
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
