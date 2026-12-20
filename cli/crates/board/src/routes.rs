use crate::audit;
use crate::board::Board;
use crate::card::{COLUMNS, Card, EFFORTS};
use crate::folders;
use crate::git::counted;
use crate::people::Person;
use crate::projects::checked;
use crate::review::ONLY_OPERATORS;
use crate::settings::keep_query;
use crate::showing::Showing;
use crate::tasks;
use crate::value::{cut, figure, holds, list, object, said, string, text, whole};
use crate::web::asked;
use access::Role;
use json::Value;

const LONGEST: usize = 20_000;

pub struct Refused(pub u16, pub String);

pub type Told = Result<Value, Refused>;

impl From<String> for Refused {
    fn from(why: String) -> Refused {
        match why == ONLY_OPERATORS {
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
                self.console.run(&effort, &cut(&words, LONGEST))?;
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

    fn project_call(&self, call: &Call) -> Told {
        let (flow, gone) = (&self.flow, || refuse(404, "no such project"));
        let before = flow.projects.get(call.id);
        if call.route == "DELETE /api/projects/:id" {
            before.ok_or_else(gone)?;
            let cards = flow.store.all();
            let open = |card: &&Card| card.is("project", call.id) && !card.is("column", "done");
            let used = cards.iter().filter(open).count();
            if used > 0 {
                let why = match used {
                    1 => "1 open task belongs to this project; finish or delete them first"
                        .to_string(),
                    _ => format!(
                        "{used} open tasks belong to this project; finish or delete them first"
                    ),
                };
                return Err(Refused(400, why));
            }
            flow.projects.remove(call.id)?;
            return Ok(object(vec![("ok", Value::Bool(true))]));
        }
        if call.route == "PUT /api/projects/:id" && before.is_none() {
            return Err(gone());
        }
        let id = flow.random.uuid();
        let made = checked(&flow.programs, &call.body, (&id, before.as_ref()))?;
        Ok(flow.projects.put(made)?.0)
    }

    fn jira_call(&self, call: &Call) -> Told {
        let flow = &self.flow;
        if call.route == "POST /api/jira/sync" {
            let added = flow.delivery.sync(flow)?;
            return Ok(object(vec![("added", figure(added))]));
        }
        let query = call.body.get("jql").and_then(Value::as_str);
        let query = query.filter(|query| query.chars().count() <= 2000);
        let why = "write the JQL that lists the tasks to import";
        let query = query.ok_or_else(|| refuse(400, why))?;
        keep_query(&flow.data, query)?;
        let settings = self.settings();
        let added = match settings.jira.is_some() {
            true => flow.delivery.sync(flow)?,
            false => 0,
        };
        Ok(object(vec![
            ("jql", string(settings.jql)),
            ("added", figure(added)),
        ]))
    }

    fn folder_call(&self, call: &Call) -> Told {
        let programs = &self.flow.programs;
        if call.route == "GET /api/folders" {
            let path = asked(call.query, "path").unwrap_or_default();
            return Ok(folders::within(programs, &path)?);
        }
        let paths = list(&call.body, "paths").iter().take(30);
        let looked = paths.map(|path| folders::looked(programs, &said(Some(path))));
        let looked = Value::Array(looked.collect());
        Ok(object(vec![("folders", looked)]))
    }

    pub(crate) fn call(&self, call: &Call) -> Told {
        match call.route {
            "GET /api/words" => Ok(Showing::asked(call.query).words()),
            "GET /api/state" => Ok(self.state(call.person)),
            "POST /api/cards" => self.made(call),
            "GET /api/accounts" => {
                let language = asked(call.query, "language");
                let language = language.filter(|given| given.chars().all(char::is_alphabetic));
                let language = language.filter(|given| !given.is_empty());
                let language = language.as_deref().unwrap_or("en");
                Ok(self.accounts.read(&self.flow.delivery.home, language)?)
            }
            "GET /api/audit" => {
                let file = self.flow.delivery.home.join("logs").join("audit.jsonl");
                let before = asked(call.query, "before").and_then(|at| at.parse().ok());
                let wanted = asked(call.query, "q").unwrap_or_default();
                Ok(audit::page(&file, before, &wanted)?)
            }
            "GET /api/spaces" => {
                let fresh = asked(call.query, "fresh").is_some();
                Ok(self.spaces.all(&self.settings(), fresh))
            }
            route if route.contains("/api/console") => self.console_call(call),
            route if route.contains("/api/projects") => self.project_call(call),
            route if route.contains("/api/jira/") => self.jira_call(call),
            route if route.contains("/api/folders") => self.folder_call(call),
            _ => self.card_call(call),
        }
    }

    fn card_call(&self, call: &Call) -> Told {
        let card = self.flow.store.get(call.id).ok_or_else(missing)?;
        if !call.person.sees(&card) {
            return Err(missing());
        }
        if !call.route.starts_with("GET ") && call.person.is_at_least(Role::Operator) {
            self.flow
                .store
                .edit(call.id, |card| call.person.takes(card));
        }
        self.task_call(call, &card)
    }

    pub(crate) fn patched(&self, call: &Call) -> Told {
        let settings = self.settings();
        let title = text(&call.body, "title").trim();
        let model = call.body.get("model").and_then(Value::as_str);
        self.flow.store.change(call.id, |card| {
            if !title.is_empty() {
                card.say("title", title);
            }
            if let Some(effort) = effort(&call.body) {
                card.say("effort", effort);
            }
            if let Some(model) = model {
                card.say("model", &self.chosen_model(&settings, model));
            }
        });
        self.shown(call.id)
    }

    pub(crate) fn messaged(&self, call: &Call, card: &Card) -> Told {
        let words = said(call.body.get("text")).trim().to_string();
        if words.is_empty() {
            return Err(refuse(400, "write a message first"));
        }
        let runner = &self.flow.runner;
        if runner.running(call.id) && !runner.alive(call.id) {
            let why = "the agent is still starting; wait a moment";
            return Err(refuse(400, why));
        }
        let effort = effort(&call.body).unwrap_or(card.text("effort"));
        if card.is("planState", "pending") && crate::asks::pending(card, None).is_none() {
            let work = |card: &mut Card| card.say("planState", "none");
            self.flow.store.edit(call.id, work);
        }
        self.flow.say(call.id, &cut(&words, LONGEST), effort);
        self.shown(call.id)
    }

    pub(crate) fn planned_call(&self, call: &Call) -> Told {
        let (flow, body) = (&self.flow, &call.body);
        match text(body, "choice") {
            "keep" => {
                let none = Value::Array(Vec::new());
                let comments = body.get("comments").unwrap_or(&none);
                let alone = comments.as_array().is_none_or(<[Value]>::is_empty);
                let words = match said(body.get("feedback")) {
                    words if words.is_empty() && alone => {
                        "Keep planning: look again and improve the plan.".to_string()
                    }
                    words => cut(&words, LONGEST),
                };
                flow.reconsider(call.person, call.id, (&words, comments))?;
            }
            "dismiss" => flow.dismiss(call.person, call.id)?,
            "accept" | "auto" | "manual" => flow.accept(call.person, call.id)?,
            _ => return Err(refuse(400, "accept the plan or keep planning")),
        }
        self.shown(call.id)
    }

    pub(crate) fn moved(&self, call: &Call) -> Told {
        let column = text(&call.body, "column");
        if !COLUMNS.contains(&column) {
            return Err(refuse(400, "unknown column"));
        }
        self.flow.move_to(call.id, column)?;
        self.shown(call.id)
    }

    pub(crate) fn compared(&self, call: &Call, card: &Card) -> Told {
        if card.text("worktree").is_empty() {
            return Ok(object(vec![("diff", string(""))]));
        }
        let diff = tasks::changes(&self.flow.programs, card);
        let (added, removed) = counted(&diff);
        let same = |name: &str, now: u64| whole(&card.0, name) == Some(now as i64);
        if !same("added", added) || !same("removed", removed) {
            self.flow.store.changed((call.id, false), |card| {
                card.set("added", figure(added));
                card.set("removed", figure(removed));
            });
        }
        Ok(object(vec![("diff", string(diff))]))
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
