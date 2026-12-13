use crate::palette::Palette;
use crate::theme::Theme;
use desk::draft::Draft;
use desk::git::{self, Worktree};
use desk::tab::Tab;
use desk::{Handle, Pending};
use gpui::{Context, FocusHandle, ScrollHandle, SystemNotification};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(40);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Diff,
    Tasks,
    Agents,
    Usage,
}

pub struct Repo {
    pub path: String,
    pub name: String,
    pub worktrees: Vec<Worktree>,
}

/// Where the editor's text was drawn and the width of one of its chars.
pub type TextBox = std::rc::Rc<std::cell::Cell<Option<(gpui::Bounds<gpui::Pixels>, gpui::Pixels)>>>;

pub struct Root {
    pub workspace: String,
    pub repos: Vec<Repo>,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub draft: Draft,
    pub composing: desk::ime::Composing,
    /// Where the editor's text is drawn and how wide one of its chars is.
    pub text_box: TextBox,
    pub suggested: usize,
    pub unsuggested: bool,
    pub files: HashMap<String, Vec<String>>,
    pub split: Option<usize>,
    pub side_by_side: bool,
    pub sheet_page: usize,
    pub chat_beside: ScrollHandle,
    pub recalled: Option<usize>,
    pub focus: FocusHandle,
    pub side: Side,
    pub palette: Option<Palette>,
    pub theme: Theme,
    pub dark: bool,
    pub trust: Option<String>,
    pub open: HashSet<(usize, usize)>,
    pub file: usize,
    pub scroll: ScrollHandle,
    pub problem: Option<String>,
}

fn name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

impl Root {
    pub fn new(workspace: String, cx: &mut Context<Self>) -> Root {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                if this.update(cx, |root, cx| root.poll(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut root = Root {
            repos: Vec::new(),
            tabs: Vec::new(),
            active: 0,
            draft: Draft::default(),
            composing: desk::ime::Composing::default(),
            text_box: Default::default(),
            suggested: 0,
            unsuggested: false,
            files: HashMap::new(),
            split: None,
            side_by_side: false,
            sheet_page: 0,
            chat_beside: ScrollHandle::new(),
            recalled: None,
            focus: cx.focus_handle(),
            side: Side::Diff,
            palette: None,
            theme: Theme::dark(),
            dark: true,
            trust: None,
            open: HashSet::new(),
            file: 0,
            scroll: ScrollHandle::new(),
            problem: None,
            workspace,
        };
        root.rescan();
        let first = root.workspace.clone();
        root.open_folder(first);
        root
    }

    pub fn rescan(&mut self) {
        let mut folders = vec![self.workspace.clone()];
        if let Ok(inside) = std::fs::read_dir(&self.workspace) {
            let mut found: Vec<String> = inside
                .flatten()
                .map(|entry| entry.path().to_string_lossy().into_owned())
                .filter(|path| std::path::Path::new(&format!("{path}/.git")).exists())
                .collect();
            found.sort();
            folders.extend(found);
        }
        self.repos = folders
            .into_iter()
            .filter(|path| std::path::Path::new(&format!("{path}/.git")).exists())
            .map(|path| Repo {
                name: name(&path),
                worktrees: git::worktrees(&path),
                path,
            })
            .collect();
    }

    pub fn tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active)
    }

    /// Goes to the session of this folder, opening it, and asking first
    /// whether to trust its files when the person never did.
    pub fn open_folder(&mut self, folder: String) {
        if let Some(at) = self.tabs.iter().position(|tab| tab.root == folder) {
            self.active = at;
            return;
        }
        match cli_trusted(&folder) {
            true => self.start(folder, true),
            false => self.trust = Some(folder),
        }
    }

    pub fn start(&mut self, folder: String, trusted: bool) {
        self.trust = None;
        let mut tab = Tab::new(folder.clone());
        tab.handle = Some(Handle::start(folder, trusted, Arc::new(|| {})));
        tab.refresh_diff();
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
        self.file = 0;
    }

    pub fn trusted(&mut self, trusting: bool) {
        let Some(folder) = self.trust.take() else {
            return;
        };
        if trusting && let Err(problem) = desk::session::trust(&folder) {
            self.problem = Some(problem);
        }
        self.start(folder, trusting);
    }

    pub fn close(&mut self, at: usize) {
        if at < self.tabs.len() {
            let mut tab = self.tabs.remove(at);
            tab.send("/exit");
            self.active = self.active.min(self.tabs.len().saturating_sub(1));
            self.split = self
                .split
                .filter(|other| *other < self.tabs.len() && *other != self.active);
        }
    }

    pub fn toggle_theme(&mut self) {
        self.dark = !self.dark;
        self.theme = if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        };
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        let active = self.active;
        for (at, tab) in self.tabs.iter_mut().enumerate() {
            let drained = tab.drain();
            changed |= drained.changed;
            if drained.finished {
                self.files.remove(&tab.root);
            }
            if drained.finished || (tab.stale && !tab.transcript.busy) {
                tab.refresh_diff();
            }
            if drained.waiting && at != active {
                cx.show_system_notification(waiting(tab));
            }
        }
        if changed {
            if self.tabs.get(active).is_some_and(|tab| tab.transcript.busy) {
                self.scroll.scroll_to_bottom();
            }
            cx.notify();
        }
    }
}

fn cli_trusted(folder: &str) -> bool {
    desk::session::trusted(folder).unwrap_or(false)
}

fn waiting(tab: &Tab) -> SystemNotification {
    let body = match tab.pending.back() {
        Some(Pending::Approve { summary, .. }) => format!("Aprovar {summary}?"),
        Some(Pending::Ask { .. }) => "Uma pergunta espera sua resposta".to_string(),
        Some(Pending::Review { .. }) => "Um documento espera sua aprovação".to_string(),
        Some(Pending::Sheet { .. }) => "Uma tela espera você".to_string(),
        None => String::new(),
    };
    SystemNotification {
        tag: tab.root.clone().into(),
        title: format!("beta · {}", tab.title()).into(),
        body: body.into(),
        actions: Vec::new(),
    }
}
