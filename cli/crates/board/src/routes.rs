use crate::audit;
use crate::board::Board;
use crate::bounds;
use crate::card::{COLUMNS, Card, EFFORTS};
use crate::git::counted;
use crate::images;
use crate::opinion;
use crate::owners::Owner;
use crate::people::Person;
use crate::queue::Waiting;
use crate::review::{ONLY_OPERATORS, ONLY_OPERATORS_LIFT};
use crate::settings::keep_query;
use crate::tasks;
use crate::titles;
use crate::value::{figure, holds, object, said, string, text, whole};
use crate::web::asked;
use access::Role;
use json::Value;

pub struct Refused(pub u16, pub String);

pub type Told = Result<Value, Refused>;

impl From<String> for Refused {
    fn from(why: String) -> Refused {
        match why == ONLY_OPERATORS || why == ONLY_OPERATORS_LIFT {
            true => Refused(403, why),
            false => Refused(500, why),
        }
    }
}

pub struct Call<'a> {
    pub route: &'a str,
    pub id: &'a str,
    pub query: &'a str,
    pub body: Value,
    pub person: &'a Person,
}

pub fn refuse(status: u16, why: &str) -> Refused {
    Refused(status, why.to_string())
}

fn missing() -> Refused {
    refuse(404, "no such task")
}

pub fn effort(body: &Value) -> Option<&'static str> {
    let given = text(body, "effort");
    EFFORTS.into_iter().find(|effort| *effort == given)
}

impl Board {
    fn shown(&self, id: &str) -> Told {
        self.flow
            .store
            .get(id)
            .map(|card| card.0)
            .ok_or_else(missing)
    }

    fn console_call(&self, call: &Call) -> Told {
        bounds::told(&call.body).map_err(|why| refuse(400, &why))?;
        let effort = self.settings().effort;
        match call.route {
            "POST /api/console" => {
                let words = said(call.body.get("text")).trim().to_string();
                if words.is_empty() {
                    return Err(refuse(400, "type a command first"));
                }
                self.console.card(&effort);
                if self.console.starting() {
                    let why = "the console is still starting; wait a moment";
                    return Err(refuse(400, why));
                }
                self.console.run(&effort, &words)?;
            }
            "POST /api/console/dialog" => {
                let given = dialog(&call.body)?;
                if !self.console.reply(given.0, given.1) {
                    return Err(refuse(409, "that dialog is no longer open"));
                }
            }
            "POST /api/console/stop" => {
                let stopped = Value::Bool(self.console.interrupt());
                return Ok(object(vec![("stopped", stopped)]));
            }
            _ => self.console.forget(),
        }
        Ok(self.console.card(&effort).0)
    }

    fn jira_call(&self, call: &Call) -> Told {
        let flow = &self.flow;
        if call.route == "POST /api/jira/sync" {
            let added = flow.delivery.sync(flow, call.person)?;
            return Ok(object(vec![("added", figure(added))]));
        }
        let query = call.body.get("jql").and_then(Value::as_str);
        let query = query.filter(|query| query.chars().count() <= 2000);
        let why = "write the JQL that lists the tasks to import";
        let query = query.ok_or_else(|| refuse(400, why))?;
        keep_query(&flow.data, query)?;
        let (jira, _) = flow.issues_of(&Owner::from(call.person))?;
        let added = match jira.is_some() {
            true => flow.delivery.sync(flow, call.person)?,
            false => 0,
        };
        Ok(object(vec![
            ("jql", string(self.settings().jql)),
            ("added", figure(added)),
        ]))
    }

    fn audited(&self, call: &Call) -> Told {
        let file = self.flow.delivery.home.join("logs").join("audit.jsonl");
        let filter = audit::Filter::asked(call.query).map_err(|why| refuse(400, &why))?;
        if asked(call.query, "counts").is_some() {
            let spans = audit::Spans::asked(call.query).map_err(|why| refuse(400, &why))?;
            return Ok(audit::counts(&self.ledger, &file, (&filter, &spans))?);
        }
        let before = asked(call.query, "before").and_then(|at| at.parse().ok());
        Ok(audit::page(&self.ledger, &file, (before, &filter))?)
    }

    pub(crate) fn call(&self, call: &Call) -> Told {
        match call.route {
            "GET /api/words" => Ok(self.spoken(call)),
            "GET /api/state" => Ok(self.state(call.person)?),
            "POST /api/cards" => self.made(call),
            "GET /api/audit" => self.audited(call),
            "GET /api/usage" => self.spending(call),
            "GET /api/spaces" => {
                let fresh = asked(call.query, "fresh").is_some();
                Ok(self.spaces.all(&self.settings(), fresh))
            }
            "GET /api/accounts" | "GET /api/permissions" | "PUT /api/permissions" => {
                self.own_call(call)
            }
            "GET /api/server/usage" => self.measured(call.person),
            "GET /api/server" | "PUT /api/server" | "PUT /api/server/restart" => {
                self.server_call(call)
            }
            "GET /api/people" | "PUT /api/people" | "POST /api/people" => self.people_call(call),
            route if route.contains("/api/profile") => self.profile_call(call),
            route if route.contains("/api/github") => self.github_call(call),
            route if route.contains("/api/mine") => self.own_call(call),
            route if route.contains("/api/console") => self.console_call(call),
            route if route.contains("/api/projects") => self.project_call(call),
            route if route.contains("/api/jira/") => self.jira_call(call),
            route if route.contains("/api/folders") => self.folder_call(call),
            route if route.contains("/api/inbox") => self.inbox_call(call),
            "GET /api/rules" | "DELETE /api/rules" => self.rules_call(call),
            "PUT /api/squad" => self.squad_call(call),
            "GET /api/squad/files" => self.squad_files(call),
            route if route.contains("/api/company") => self.company_call(call),
            _ => self.card_call(call),
        }
    }

    fn card_call(&self, call: &Call) -> Told {
        let card = self.flow.store.get(call.id).ok_or_else(missing)?;
        if !call.person.sees(&card) {
            return Err(missing());
        }
        bounds::told(&call.body).map_err(|why| refuse(400, &why))?;
        if !call.route.starts_with("GET ") && call.person.is_at_least(Role::Operator) {
            self.flow
                .store
                .edit(call.id, |card| call.person.takes(card));
        }
        self.task_call(call, &card)
    }

    pub(crate) fn patched(&self, call: &Call) -> Told {
        let title = titles::edited(text(&call.body, "title")).map_err(|why| refuse(400, &why))?;
        let model = call.body.get("model").and_then(Value::as_str);
        let model = model.map(|model| self.chosen_model(call.person, model));
        let tiers = call.body.get("tiers");
        let tiers = tiers.map(|given| self.chosen_tiers(call.person, given));
        let asked = self.asked(call)?;
        self.flow.store.change(call.id, |card| {
            asked.apply(card);
            if !title.is_empty() {
                card.say("title", &title);
                card.say(titles::BY, titles::HAND);
            }
            if let Some(effort) = effort(&call.body) {
                card.say("effort", effort);
            }
            if let Some(model) = &model {
                card.say("model", model);
            }
            if let Some(tiers) = &tiers {
                card.set("tiers", tiers.clone());
            }
        });
        self.shown(call.id)
    }

    pub(crate) fn messaged(&self, call: &Call, card: &Card) -> Told {
        let words = said(call.body.get("text")).trim().to_string();
        let images = images::read(&call.body).map_err(|why| refuse(400, &why))?;
        if words.is_empty() && images.is_empty() {
            return Err(refuse(400, "write a message first"));
        }
        let effort = effort(&call.body).unwrap_or(card.text("effort"));
        let shelf = (self.flow.data.as_path(), call.id);
        let images = images::keep(shelf, self.flow.random.as_ref(), &images)?;
        if self.flow.runner.running(call.id) {
            let waiting = Waiting {
                text: words,
                images,
                effort: effort.to_string(),
                by: call.person.clone(),
            };
            let queued = self.flow.enqueue(call.id, &waiting);
            queued.map_err(|why| refuse(400, &why))?;
            return self.shown(call.id);
        }
        self.flow.heard(call.id, (&words, images), effort);
        self.shown(call.id)
    }

    pub(crate) fn planned_call(&self, call: &Call) -> Told {
        let (flow, body) = (&self.flow, &call.body);
        match text(body, "choice") {
            "keep" => {
                let comments = body.get("comments").and_then(Value::as_array);
                let alone = comments.is_none_or(<[Value]>::is_empty);
                let words = match said(body.get("feedback")) {
                    words if words.is_empty() && alone => {
                        "Keep planning: look again and improve the plan.".to_string()
                    }
                    words => words,
                };
                flow.reconsider(call.person, call.id, (&words, body))?;
            }
            "dismiss" => flow.dismiss(call.person, call.id)?,
            "return" => flow.returned(call.person, call.id)?,
            "accept" | "auto" | "manual" => flow.accept(call.person, call.id, body)?,
            _ => return Err(refuse(400, "accept the plan or keep planning")),
        }
        self.shown(call.id)
    }

    pub(crate) fn moved(&self, call: &Call) -> Told {
        let column = text(&call.body, "column");
        if !COLUMNS.contains(&column) {
            return Err(refuse(400, "unknown column"));
        }
        if matches!(column, "done" | "backlog") {
            self.freed(call)?;
        }
        self.flow.move_to(call.id, column)?;
        self.shown(call.id)
    }

    pub(crate) fn compared(&self, call: &Call, card: &Card) -> Told {
        if card.text("worktree").is_empty() {
            return Ok(object(vec![("diff", string(""))]));
        }
        let read = || tasks::changes(&self.flow.programs, card);
        let diff = self.sharing.read(call.id, read);
        let (added, removed) = counted(&diff);
        let same = |name: &str, now: u64| whole(&card.0, name) == Some(now as i64);
        if !same("added", added) || !same("removed", removed) {
            self.flow.store.changed((call.id, false), |card| {
                card.set("added", figure(added));
                card.set("removed", figure(removed));
            });
        }
        crate::threads::refreshed(&self.flow.store, call.id, &diff);
        let map = self.flow.remapped(card, &diff);
        let readers = match call.person.is_at_least(Role::Operator) {
            true => self.readers(card, call.person),
            false => Vec::new(),
        };
        Ok(object(vec![
            ("print", string(opinion::print(&diff))),
            ("diff", string(diff.as_str())),
            ("map", map),
            (
                "readers",
                Value::Array(readers.iter().map(string).collect()),
            ),
        ]))
    }

    pub(crate) fn after(&self, call: &Call, done: Result<(), String>) -> Told {
        done?;
        self.shown(call.id)
    }
}

pub fn dialog(body: &Value) -> Result<(i64, (Option<&Value>, bool)), Refused> {
    let asked = whole(body, "asked");
    let asked = asked.ok_or_else(|| refuse(400, "name the dialog being answered"))?;
    Ok((asked, (body.get("value"), holds(body.get("closed")))))
}
