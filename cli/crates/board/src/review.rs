use crate::asks::{
    Answered, Comment, accepted, allowance, allowed_already, answered, changing, comments_of,
    listed, pending, quoted,
};
use crate::card::{Card, item, mode_for, spoken};
use crate::events::PAGES;
use crate::flow::Flow;
use crate::outline::planned;
use crate::people::Person;
use crate::prompts::{implementing, planning, revising};
use crate::replanning::{Edited, edited};
use crate::runner::{Ended, Heed};
use crate::value::{list, object, set, string, text, whole};
use access::Role;
use json::Value;

type Told = Result<(), String>;

const NO_PLAN: &str = "there is no plan waiting for approval";
pub const GONE: &str = "that question was already answered or the agent stopped waiting for it";
const FIXED: &str = "these are files to approve whole; say what to change instead";
const OTHER_PLAN: &str = "the plan changed meanwhile; read the new one before accepting it";
pub const ONLY_OPERATORS: &str = "only an operator may tell the agent what to do: allow, refuse or pick one of the answers offered, or ask an operator to write it";
pub const ONLY_OPERATORS_LIFT: &str = "only an operator may approve a plan in auto mode: approve it without auto mode, or ask an operator";

fn may_tell(person: &Person) -> Result<(), String> {
    match person.is_at_least(Role::Operator) {
        true => Ok(()),
        false => Err(ONLY_OPERATORS.to_string()),
    }
}

fn verdict(approved: bool, said: &str, comments: Value) -> Value {
    item(
        "verdict",
        vec![
            ("approved", Value::Bool(approved)),
            ("said", string(said)),
            ("comments", comments),
        ],
    )
}

fn signed(mut said: Value, by: &Person) -> Value {
    if *by != Person::server() {
        let who = vec![("id", string(&by.id)), ("name", string(&by.name))];
        set(&mut said, "by", object(who));
    }
    said
}

fn last_plan(items: &[Value]) -> Option<usize> {
    items.iter().rposition(|item| text(item, "kind") == "plan")
}

fn replanned(card: &Card, body: &Value) -> Result<Option<Edited>, String> {
    let Some(steps) = body.get("steps").filter(|steps| **steps != Value::Null) else {
        return Ok(None);
    };
    let plan = last_plan(card.items()).and_then(|at| card.items().get(at));
    let plan = plan.filter(|plan| text(plan, "id") == text(body, "plan"));
    if plan.ok_or(OTHER_PLAN)?.get("fixed").is_some() {
        return Err(FIXED.to_string());
    }
    edited(card.text("plan"), steps)
}

fn amended(card: &mut Card, verdict: &mut Value, changed: Option<&Edited>) {
    let Some(changed) = changed else { return };
    set(verdict, "edited", Value::Bool(true));
    card.items_with(|items| {
        if let Some(plan) = last_plan(items).and_then(|at| items.get_mut(at)) {
            set(plan, "plan", string(&changed.plan));
            set(plan, "outline", changed.outline.clone());
        }
    });
}

fn approved(card: &mut Card, (by, said): (&Person, &str), changed: Option<&Edited>) {
    let mut verdict = verdict(true, said, Value::Array(Vec::new()));
    amended(card, &mut verdict, changed);
    if let Some(changed) = changed {
        card.say("plan", &changed.plan);
    }
    card.push(signed(verdict, by));
}

fn kept(
    card: &mut Card,
    by: &Person,
    (said, comments): (&str, &[Comment]),
    edited: Option<&Edited>,
) {
    let alone = comments.is_empty();
    if !alone || edited.is_some() {
        let mut verdict = verdict(false, if alone { "" } else { said }, listed(comments));
        amended(card, &mut verdict, edited);
        card.push(signed(verdict, by));
    }
    if alone {
        card.push(spoken("user", said));
    }
}

fn reviewed(card: &mut Card, by: &Person, given: &Answered) {
    let edited = given.edited.as_ref();
    if given.mode.is_none() {
        kept(card, by, (&given.said, &given.comments), edited);
        card.say("planState", "none");
        return;
    }
    approved(card, (by, &given.said), edited);
    card.say("planState", "accepted");
    card.say("column", "working");
    card.say("mode", mode_for("working"));
}

impl Flow {
    pub fn answer(&self, by: &Person, id: &str, asked: i64, body: &Value) -> Result<(), String> {
        let card = self.card(id)?;
        let ask = pending(&card, Some(asked)).cloned().ok_or(GONE)?;
        self.settle(by, id, (&ask, answered(&ask, body)?))?;
        self.weighed(by, &card, (&ask, text(body, "choice")));
        Ok(())
    }

    fn settle(&self, by: &Person, id: &str, (ask, given): (&Value, Answered)) -> Told {
        let card = self.card(id)?;
        let asked = whole(ask, "asked").unwrap_or_default();
        if given.tells {
            may_tell(by)?;
        }
        if given.lifts && !by.is_at_least(Role::Operator) {
            return Err(ONLY_OPERATORS_LIFT.to_string());
        }
        let item = text(ask, "id");
        let marked = |status: &str, said: Option<&str>| {
            self.store.edit(id, |card| card.mark(item, status, said))
        };
        if marked("answered", Some(&given.said)) != Some(true) {
            return Err(GONE.to_string());
        }
        if !self.runner.answer(id, asked, given.reply.clone()) {
            marked("expired", None);
            self.store.put(id);
            let why = "the agent is no longer running; send a message to carry on";
            return Err(why.to_string());
        }
        self.store.change(id, |card| {
            if given.allow_edits {
                card.set("allowEdits", Value::Bool(true));
            }
            if text(ask, "ask") == "review" {
                reviewed(card, by, &given);
            }
            let waits = pending(card, None).is_some();
            card.say("state", if waits { "waiting" } else { "running" });
        });
        if let Some(instead) = given.instead {
            self.say(id, (&instead, Vec::new()), card.text("effort"));
        }
        Ok(())
    }

    fn review(&self, card: &Card) -> Option<i64> {
        let ask = pending(card, None).filter(|ask| text(ask, "ask") == "review");
        ask.and_then(|ask| whole(ask, "asked"))
    }

    fn judged(&self, by: &Person, (id, asked): (&str, i64), body: Vec<(&str, Value)>) -> Told {
        self.answer(by, id, asked, &object(body))
    }

    pub fn accept(&self, by: &Person, id: &str, body: &Value) -> Result<(), String> {
        let card = self.card(id)?;
        let changed = replanned(&card, body)?;
        if changed.is_some() {
            may_tell(by)?;
        }
        if let Some(asked) = self.review(&card) {
            let ask = pending(&card, Some(asked)).cloned().ok_or(GONE)?;
            return self.settle(by, id, (&ask, accepted(&ask, changed)?));
        }
        if !card.is("planState", "pending") {
            return Err(NO_PLAN.to_string());
        }
        self.store.change(id, |card| {
            card.say("planState", "accepted");
            card.say("column", "working");
            approved(card, (by, "Approved"), changed.as_ref());
        });
        self.background(id, |flow, id| {
            let card = flow.card(id)?;
            let project = flow.projects.of(&card);
            let work = implementing(&card, project.as_ref());
            let prompt = match card.text("session") {
                "" => format!("{}\n\n{work}", planning(&card, project.as_ref())),
                _ => work,
            };
            flow.turn(id, prompt, &[])
        });
        Ok(())
    }

    pub fn dismiss(&self, by: &Person, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if let Some(asked) = self.review(&card) {
            return self.judged(by, (id, asked), vec![("verdict", string("dismiss"))]);
        }
        if !card.is("planState", "pending") {
            return Err(NO_PLAN.to_string());
        }
        self.store.change(id, |card| {
            card.say("planState", "none");
            card.push(spoken("user", "Dismissed"));
        });
        Ok(())
    }

    pub fn reconsider(&self, by: &Person, id: &str, (words, body): (&str, &Value)) -> Told {
        may_tell(by)?;
        let card = self.card(id)?;
        let changed = replanned(&card, body)?;
        let comments = comments_of(body.get("comments"));
        if let Some(asked) = self.review(&card) {
            let ask = pending(&card, Some(asked)).cloned().ok_or(GONE)?;
            let given = changing(&ask, (words, &comments), changed)?;
            return self.settle(by, id, (&ask, given));
        }
        if !card.is("planState", "pending") {
            return Err(NO_PLAN.to_string());
        }
        if comments.is_empty() && changed.is_none() {
            self.start(id, (words.to_string(), true));
            return Ok(());
        }
        let said = match words {
            "" => "Stayed in plan mode",
            words => words,
        };
        self.store.change(id, |card| {
            kept(card, by, (said, &comments), changed.as_ref());
        });
        let told = revising(
            &quoted(&comments, words),
            changed.as_ref().map(|edited| edited.plan.as_str()),
        );
        self.start(id, (told, false));
        Ok(())
    }
}

impl Heed for Flow {
    fn asked(&self, id: &str, ask: &Value) -> bool {
        let Ok(card) = self.card(id) else {
            return false;
        };
        let Some(asked) = whole(ask, "asked") else {
            return false;
        };
        if allowed_already(&card, ask) {
            self.runner.answer(id, asked, allowance(true));
            self.did(id, "approve", &[("tool", text(ask, "tool"))]);
            let said = "Allowed: all edits are allowed this session";
            let item = text(ask, "id");
            self.store
                .edit(id, |card| card.mark(item, "answered", Some(said)));
            return true;
        }
        if self.trusted(&card, (asked, ask)) {
            return true;
        }
        let pages = list(ask, "pages");
        if text(ask, "ask") == "review" && !pages.is_empty() {
            let texts: Vec<&str> = pages.iter().map(|page| text(page, "text")).collect();
            let plan = texts.join(PAGES).trim().to_string();
            let mut shown = planned(&plan);
            if pages.len() > 1
                || pages
                    .iter()
                    .any(|page| !matches!(text(page, "name"), "" | "Plan"))
            {
                set(&mut shown, "fixed", Value::Bool(true));
            }
            self.store.edit(id, |card| {
                card.say("plan", &plan);
                card.say("planState", "pending");
                card.say("column", "planning");
                crate::titles::planned(card, shown);
            });
        }
        false
    }

    fn turned(&self, id: &str, ended: &Ended) {
        if let Err(why) = self.finished(id, ended) {
            self.fail(id, &why);
        }
    }
}
