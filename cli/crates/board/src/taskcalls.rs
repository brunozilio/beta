use crate::board::Board;
use crate::card::Card;
use crate::images;
use crate::lines;
use crate::routes::{Call, Told, dialog, refuse};
use crate::tasks;
use crate::value::{object, said, string, text, whole};
use crate::web::asked;
use json::Value;

const MOST: usize = 8;
const WORKING: &str =
    "the agent is still working; wait for it to finish or stop it before opening the pull request";
const WAITING: &str =
    "the agent is waiting for an answer; answer or stop it before opening the pull request";

pub(crate) fn ranked(listed: Vec<String>, query: &str) -> Vec<Value> {
    let query = query.to_lowercase();
    let fits = |path: &String| path.to_lowercase().contains(&query);
    let mut found: Vec<String> = listed.into_iter().filter(fits).collect();
    let named = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or("").to_lowercase();
        !name.starts_with(&query)
    };
    found.sort_by_key(|path| (named(path), path.chars().count()));
    found.into_iter().take(MOST).map(Value::String).collect()
}

fn busy(card: &Card) -> Option<&'static str> {
    match card.text("state") {
        "running" => Some(WORKING),
        "waiting" => Some(WAITING),
        _ => None,
    }
}

impl Board {
    fn rewound(&self, call: &Call) -> Told {
        let flow = &self.flow;
        if call.route.starts_with("GET ") {
            let item = asked(call.query, "item").unwrap_or_default();
            let files = flow.rewinding(call.id, &item)?;
            let files = files.iter().map(|file| file.value()).collect();
            return Ok(object(vec![("files", Value::Array(files))]));
        }
        let item = said(call.body.get("item"));
        self.after(call, flow.rewind(call.id, &item))
    }

    fn removed(&self, call: &Call, card: &Card) -> Told {
        self.flow.runner.close(call.id);
        self.flow.unread(call.id);
        if !card.text("worktree").is_empty() {
            tasks::drop_trees(&self.flow.programs, card);
        }
        self.flow.store.remove(call.id);
        images::forget(&self.flow.data, call.id);
        Ok(object(vec![("ok", Value::Bool(true))]))
    }

    fn started(&self, call: &Call) -> Told {
        if self.flow.runner.running(call.id) {
            return Err(refuse(400, "this task is already running"));
        }
        self.flow.start(call.id, (String::new(), true));
        self.after(call, Ok(()))
    }

    fn delivered(&self, call: &Call, card: &Card) -> Told {
        if let Some(why) = busy(card) {
            return Err(refuse(409, why));
        }
        let mut results = card.items().iter().rev();
        let last = results.find(|item| text(item, "kind") == "result");
        let summary = last.map_or("", |item| text(item, "text"));
        let done = self.flow.delivery.deliver(&self.flow, call.id, summary);
        self.after(call, done)
    }

    fn answered(&self, call: &Call) -> Told {
        let number = whole(&call.body, "asked");
        let number = number.ok_or_else(|| refuse(400, "name the question being answered"))?;
        if text(&call.body, "choice") == "rule" {
            self.flow.ruled(call.person, call.id, number)?;
            return self.after(call, Ok(()));
        }
        let done = self.flow.answer(call.person, call.id, number, &call.body);
        self.after(call, done)
    }

    pub(crate) fn task_call(&self, call: &Call, card: &Card) -> Told {
        let flow = &self.flow;
        match call.route {
            "PATCH /api/cards/:id" => self.patched(call),
            "DELETE /api/cards/:id" => self.removed(call, card),
            "POST /api/cards/:id/start" => self.started(call),
            "POST /api/cards/:id/plan" => self.planned_call(call),
            "POST /api/cards/:id/message" => self.messaged(call, card),
            "POST /api/cards/:id/probe" => self.after(call, flow.checked(call.id)),
            "POST /api/cards/:id/stop" => {
                let stopped = flow.stopped(call.id);
                Ok(object(vec![("stopped", Value::Bool(stopped))]))
            }
            "POST /api/cards/:id/answer" => self.answered(call),
            "POST /api/cards/:id/dialog" => {
                let (number, given) = dialog(&call.body)?;
                match flow.runner.dialog(call.id, number, given) {
                    true => self.after(call, Ok(())),
                    false => Err(refuse(409, "that dialog is no longer open")),
                }
            }
            "POST /api/cards/:id/move" => self.moved(call),
            "POST /api/cards/:id/queued" | "DELETE /api/cards/:id/queued" => self.queued_call(call),
            "POST /api/cards/:id/deliver" => self.delivered(call, card),
            "GET /api/cards/:id/rewind" | "POST /api/cards/:id/rewind" => self.rewound(call),
            "GET /api/cards/:id/diff" => self.compared(call, card),
            "GET /api/cards/:id/files" => {
                let query = asked(call.query, "q").unwrap_or_default();
                let listed = tasks::files(&flow.programs, card);
                let files = Value::Array(ranked(listed, &query));
                Ok(object(vec![("files", files)]))
            }
            "GET /api/cards/:id/lines" => {
                let found = lines::range(&flow.programs, card, call.query);
                found.map_err(|why| refuse(400, &why))
            }
            "POST /api/cards/:id/merge" => self.merged(call, card),
            "PUT /api/cards/:id/brief" => self.briefed(call),
            route if crate::opinion::ROUTES.contains(&route) => self.opinion_call(call, card),
            route if crate::threads::ROUTES.contains(&route) => self.talked(call, card),
            _ => Err(refuse(404, "no such route")),
        }
    }
}

pub fn failed(why: &str) -> Value {
    object(vec![("error", string(why))])
}
