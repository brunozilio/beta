use crate::asks::OTHER;
use crate::board::Board;
use crate::card::Card;
use crate::concluding::skipped;
use crate::due::claimed;
use crate::guarding::{WORKING, free};
use crate::images;
use crate::lanes::queued;
use crate::lines;
use crate::making::{self, made};
use crate::pulls;
use crate::queue::Waiting;
use crate::resuming::{CARRY_ON, building};
use crate::routes::{Call, Told, dialog, refuse};
use crate::serving::modeled;
use crate::starting::{starts, unheard};
use crate::tasks;
use crate::value::{object, said, string, text, whole};
use crate::web::asked;
use json::Value;

const MOST: usize = 8;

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
        self.freed(call)?;
        self.flow.runner.close(call.id);
        self.flow.unread(call.id);
        if !card.text("worktree").is_empty() {
            tasks::drop_trees(&self.flow.programs, card);
            self.flow
                .unkept(std::path::Path::new(card.text("worktree")));
        }
        self.flow.store.remove(call.id);
        self.flow.crew.forget(call.id);
        self.flow.runner.agents.forget(call.id);
        images::forget(&self.flow.data, call.id);
        making::forget(&self.flow.data, call.id);
        Ok(object(vec![("ok", Value::Bool(true))]))
    }

    fn started(&self, call: &Call) -> Told {
        if self.flow.runner.running(call.id) {
            return Err(refuse(400, "this task is already running"));
        }
        let card = self.flow.card(call.id)?;
        if starts(&card) {
            return Err(refuse(400, "this task is already running"));
        }
        if queued(&card) {
            return Err(refuse(409, "this task is already in the queue"));
        }
        modeled(&card)?;
        match building(&card) || unheard(&card) {
            true => {
                let waiting = Waiting::of(CARRY_ON, card.text("effort"), call.person);
                self.flow.heard(call.id, waiting);
            }
            false => self.flow.start(call.id, (String::new(), true)),
        }
        self.after(call, Ok(()))
    }

    fn delivered(&self, call: &Call, card: &Card) -> Told {
        free(card)?;
        if made(card).is_some() {
            return Err(refuse(409, making::NO_PULL));
        }
        let claim = self.flow.store.change(call.id, claimed).flatten();
        let claim = claim.ok_or_else(|| refuse(409, WORKING))?;
        if skipped(card) {
            (self.noted)(call.person, "review skip", &[("task", call.id)]);
        }
        let done = self.flow.opens_pulls(call.id);
        self.flow.paid(call.id, &claim);
        self.flow.read_due(call.id);
        if done.is_ok() {
            let had = card.items().len();
            self.flow.store.change(call.id, |now| {
                now.items_with(|items| pulls::opened_by(items, had, call.person));
            });
        }
        self.after(call, done)
    }

    fn answered(&self, call: &Call) -> Told {
        let number = whole(&call.body, "asked");
        let number = number.ok_or_else(|| refuse(400, "name the question being answered"))?;
        if text(&call.body, "choice") == "rule" {
            let which = (number, text(&call.body, "item"));
            self.flow.ruled(call.person, call.id, which)?;
            return self.after(call, Ok(()));
        }
        let done = self.flow.answer(call.person, call.id, number, &call.body);
        if done.as_ref().is_err_and(|why| why == OTHER) {
            return Err(refuse(409, OTHER));
        }
        self.after(call, done)
    }

    pub(crate) fn task_call(&self, call: &Call, card: &Card) -> Told {
        let flow = &self.flow;
        match call.route {
            "PATCH /api/cards/:id" => self.moded(call).and_then(|()| self.patched(call)),
            "DELETE /api/cards/:id" => self.removed(call, card),
            crate::everyone::TAKES => self.taken(call),
            "POST /api/cards/:id/start" => self.started(call),
            "POST /api/cards/:id/plan" => self.planned_call(call),
            "POST /api/cards/:id/message" => self.messaged(call, card),
            "POST /api/cards/:id/probe" => self.after(call, flow.checked(call.id)),
            "POST /api/cards/:id/stop" => {
                let stopped = flow.stopped(call.id);
                Ok(object(vec![("stopped", Value::Bool(stopped))]))
            }
            "POST /api/cards/:id/front" => match flow.fronted(call.id) {
                true => self.after(call, Ok(())),
                false => Err(refuse(409, "this task is not in the queue")),
            },
            "POST /api/cards/:id/answer" => self.answered(call),
            "GET /api/cards/:id/drawing" | "POST /api/cards/:id/drawing" => {
                self.drawing_call(call, card)
            }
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
            "GET /api/cards/:id/map" => Ok(object(vec![("map", crate::mapping::early(card))])),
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
            "POST /api/cards/:id/reviewed" => self.reviewed(call, card),
            "POST /api/cards/:id/merge" => self.merged(call, card),
            "POST /api/cards/:id/close" => self.closed(call, card),
            "GET /api/cards/:id/agent"
            | "POST /api/cards/:id/agent"
            | "DELETE /api/cards/:id/agent" => self.agent_call(call, card),
            "GET /api/cards/:id/job" | "DELETE /api/cards/:id/job" => self.job_call(call, card),
            "POST /api/cards/:id/fix" => self.fix_call(call),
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
