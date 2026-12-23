mod acts;
mod settled;
mod witness;

pub use witness::Witness;

use sdk::Hook;

use builtin::modes::Contained;
use builtin::tools::review::{self, BYPASS, MANUAL};
use remote::audit::By;
use sdk::front::Request;
use sdk::{Answer, Past, Question};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

const LONGEST: usize = 80;

struct Now {
    by: By,
    session: String,
    asked: String,
    woken: bool,
}

pub struct Trail {
    home: PathBuf,
    workspace: String,
    watched: bool,
    now: Mutex<Now>,
    contained: OnceLock<Contained>,
}

pub fn by_hand(home: &Path, did: &str, fields: &[(&str, &str)]) {
    outside("terminal").note(home, did, fields);
}

pub fn hooks(trail: &Arc<Trail>) -> Vec<Box<dyn Hook>> {
    let mut hooks = acts::hooks(trail);
    hooks.push(settled::hook(trail));
    hooks
}

fn outside(via: &'static str) -> By {
    let within = std::env::var(remote::process::within()).unwrap_or_default();
    match within.as_str() {
        "" => By::owner(via),
        "daemon" => By::itself("daemon", "daemon"),
        _ => By::itself("agent", "agent"),
    }
}

fn given() -> Option<By> {
    let given = std::env::var(remote::process::by()).ok()?;
    By::read(&json::parse(&given).ok()?)
}

impl Trail {
    pub fn new(home: &str, workspace: &str, by: By) -> Trail {
        Trail {
            home: PathBuf::from(home),
            workspace: workspace.to_string(),
            watched: false,
            now: Mutex::new(Now {
                by,
                woken: false,
                session: String::new(),
                asked: String::new(),
            }),
            contained: OnceLock::new(),
        }
    }

    pub fn attached(home: &str, workspace: &str) -> Arc<Trail> {
        let by = given().unwrap_or_else(|| outside("terminal"));
        Arc::new(Trail::new(home, workspace, by))
    }

    pub fn printed(home: &str, workspace: &str, by: Option<By>) -> Arc<Trail> {
        let watched = by.is_some();
        let by = by.unwrap_or_else(|| outside("print"));
        Arc::new(Trail {
            watched,
            ..Trail::new(home, workspace, by)
        })
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn acting(&self, by: By) {
        self.now().by = by;
    }

    pub fn woken(&self, by_itself: bool) {
        self.now().woken = by_itself;
    }

    pub fn is_woken(&self) -> bool {
        self.now().woken
    }

    pub fn opened(&self, session: &str) {
        self.now().session = session.to_string();
    }

    pub fn by(&self) -> By {
        self.now().by.clone()
    }

    pub fn note(&self, did: &str, fields: &[(&str, &str)]) {
        self.note_by(&self.by(), did, fields);
    }

    pub fn note_by(&self, by: &By, did: &str, fields: &[(&str, &str)]) {
        let session = self.now().session.clone();
        let mut all = vec![
            ("session", session.as_str()),
            ("workspace", self.workspace.as_str()),
        ];
        all.extend_from_slice(fields);
        by.note(&self.home, did, &all);
    }

    fn told(&self, did: &str, fields: &[(&str, &str)]) {
        if !self.watched {
            self.note(did, fields);
        }
    }

    pub fn line(&self, session: &str, line: &str) {
        self.opened(session);
        self.beside(line);
    }

    pub fn beside(&self, line: &str) {
        self.now().asked.clear();
        if !line.trim().is_empty() {
            let (did, command) = toolbox::line::kind(line);
            self.told(did, &[("command", command)]);
        }
    }

    pub fn dialog(&self, title: &str) {
        let title: String = title.chars().take(LONGEST).collect();
        let former = std::mem::replace(&mut self.now().asked, title.clone());
        if former != title {
            self.told("dialog", &[("title", &title)]);
        }
    }

    pub fn always(&self, tool: &str) {
        self.told("always allow", &[("tool", tool)]);
    }

    pub fn contained_by(&self, contained: Contained) {
        let _ = self.contained.set(contained);
    }

    fn within(&self, past: &Past) -> bool {
        let contained = self.contained.get();
        contained.is_some_and(|contained| contained.ran(&past.tool, &past.args))
    }

    pub fn approved(&self, request: &Request, answer: Answer) {
        if let Some(contained) = self.contained.get() {
            contained.asked(request.tool);
        }
        let did = match answer {
            Answer::Yes => "approve",
            Answer::No => "deny",
        };
        self.told(did, &[("tool", request.tool)]);
    }

    pub fn answered(&self, questions: &[Question], answer: Option<&Vec<Vec<String>>>) {
        let planned = review::pages(questions).is_some();
        let first = answer.and_then(|all| all.first()?.first());
        let did = match (planned, answer, first.map(String::as_str)) {
            (false, Some(_), _) => "answer",
            (false, None, _) => "dismiss",
            (true, _, Some(BYPASS)) => return self.told("plan accept", &[("mode", "bypass")]),
            (true, _, Some(MANUAL)) => return self.told("plan accept", &[("mode", "default")]),
            (true, _, Some(_)) => "plan change",
            (true, _, None) => "plan dismiss",
        };
        self.told(did, &[]);
    }
}

#[cfg(test)]
mod tests;
