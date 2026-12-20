mod settled;

pub use settled::hook;

use builtin::tools::review::{self, BYPASS, MANUAL};
use remote::audit::By;
use sdk::front::Request;
use sdk::{Answer, Question};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

struct Now {
    by: By,
    session: String,
}

pub struct Trail {
    home: PathBuf,
    workspace: String,
    watched: bool,
    now: Mutex<Now>,
}

pub fn by_hand(home: &Path, did: &str, fields: &[(&str, &str)]) {
    By::owner("terminal").note(home, did, fields);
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
                session: String::new(),
            }),
        }
    }

    pub fn attached(home: &str, workspace: &str) -> Arc<Trail> {
        let by = given().unwrap_or_else(|| By::owner("terminal"));
        Arc::new(Trail::new(home, workspace, by))
    }

    pub fn printed(home: &str, workspace: &str, by: Option<By>) -> Arc<Trail> {
        let watched = by.is_some();
        let by = by.unwrap_or_else(|| By::owner("print"));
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

    pub fn opened(&self, session: &str) {
        self.now().session = session.to_string();
    }

    pub fn note(&self, did: &str, fields: &[(&str, &str)]) {
        let (by, session) = {
            let now = self.now();
            (now.by.clone(), now.session.clone())
        };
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
        if !line.trim().is_empty() {
            let (did, command) = toolbox::line::kind(line);
            self.told(did, &[("command", command)]);
        }
    }

    pub fn always(&self, tool: &str) {
        self.told("always allow", &[("tool", tool)]);
    }

    pub fn approved(&self, request: &Request, answer: Answer) {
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
