use crate::asks::{
    Answered, Comment, accepted, answered, changing, comments_of, listed, pending, quoted, reserve,
};
use crate::card::{Card, item, spoken};
use crate::drawing::{self, OPEN};
use crate::flow::Flow;
use crate::handing::settled;
use crate::moding::{EDIT, FREE, UNBOXED, choose, chosen};
use crate::people::Person;
use crate::probing::STUCK;
use crate::prompts::revising;
use crate::replanning::{Edited, edited};
use crate::resuming::{mode_of, unplanned};
use crate::risk::rejudged;
use crate::value::{object, set, string, text, whole};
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

pub(crate) fn who(by: &Person) -> Option<Value> {
    let named = || vec![("id", string(&by.id)), ("name", string(&by.name))];
    (*by != Person::server()).then(|| object(named()))
}

fn signed(mut said: Value, by: &Person) -> Value {
    if let Some(who) = who(by) {
        set(&mut said, "by", who);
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
    card.set(STUCK, Value::Null);
    if let Some(changed) = changed {
        card.say("plan", &changed.plan);
    }
    card.push(signed(verdict, by));
    rejudged(card);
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

pub(crate) fn reviewed(card: &mut Card, by: &Person, given: &Answered) {
    let edited = given.edited.as_ref();
    if given.mode.is_none() {
        kept(card, by, (&given.said, &given.comments), edited);
        unplanned(card);
        return;
    }
    approved(card, (by, &given.said), edited);
    card.say("planState", "accepted");
    card.say("column", "working");
    if let Some(mode) = given.mode.filter(|mode| *mode != EDIT) {
        choose(card, mode);
    }
    card.say("mode", mode_of(card));
}

impl Flow {
    pub fn answer(&self, by: &Person, id: &str, asked: i64, body: &Value) -> Result<(), String> {
        let card = self.card(id)?;
        let ask = pending(&card, Some(asked)).cloned().ok_or(GONE)?;
        self.settle(by, id, (&ask, answered(&ask, body)?))?;
        self.weighed(by, &card, (&ask, text(body, "choice")));
        Ok(())
    }

    pub(crate) fn settle(
        &self,
        by: &Person,
        id: &str,
        (ask, mut given): (&Value, Answered),
    ) -> Told {
        let card = self.card(id)?;
        if given.tells {
            may_tell(by)?;
        }
        if given.lifts && !by.is_at_least(Role::Operator) {
            return Err(ONLY_OPERATORS_LIFT.to_string());
        }
        if given.mode.is_some() && drawing::open(&card) {
            return Err(OPEN.to_string());
        }
        if given.lifts && !self.sandboxed() {
            return Err(UNBOXED.to_string());
        }
        if given.mode == Some(EDIT) {
            let mode = chosen(&card).filter(|mode| *mode != FREE || self.sandboxed());
            given.reply.push(("mode", string(mode.unwrap_or(EDIT))));
        }
        if given.mode.is_none() || text(ask, "ask") != "review" {
            return self.replied(by, &card, (ask, given));
        }
        let goes_on = || self.replied(by, &card, (ask, given.clone()));
        let went = match self.hands_over(&card) || self.starts_over(&card) {
            true => None,
            false => self.builds_now(id, goes_on),
        };
        let done = went.unwrap_or_else(|| {
            self.handed(by, id, (ask, &given));
            Ok(())
        });
        self.unprototyped(id);
        done
    }

    fn replied(&self, by: &Person, card: &Card, (ask, mut given): (&Value, Answered)) -> Told {
        let (id, asked) = (card.id(), whole(ask, "asked").unwrap_or_default());
        let item = text(ask, "id");
        let mut fields = settled(by);
        if !given.choice.is_empty() {
            fields.push(("choice", string(&given.choice)));
        }
        let held = self.store.edit(id, |card| {
            let taken = drawing::fits(card, ask, &given) && reserve(card, item);
            taken.then(|| {
                let seal = drawing::sealed(card, ask, &mut given);
                card.sign(item, vec![("answer", string(&given.said))]);
                seal
            })
        });
        let seal = held.flatten().ok_or(GONE)?;
        if !self.runner.answer(id, asked, given.reply.clone()) {
            self.store.change(id, |card| {
                card.mark(item, "expired", None);
                drawing::unsealed(card, ask, seal);
            });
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
            card.sign(item, fields);
            let waits = pending(card, None).is_some();
            card.say("state", if waits { "waiting" } else { "running" });
        });
        if let Some(instead) = given.instead {
            self.say(id, (&instead, Vec::new()), (card.text("effort"), ""));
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
        if drawing::open(&card) {
            return Err(OPEN.to_string());
        }
        self.build(id, |card| {
            card.say("planState", "accepted");
            card.say("column", "working");
            approved(card, (by, "Approved"), changed.as_ref());
        });
        self.unprototyped(id);
        Ok(())
    }

    pub fn dismiss(&self, by: &Person, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if let Some(asked) = self.review(&card) {
            self.judged(by, (id, asked), vec![("verdict", string("dismiss"))])?;
        } else if card.is("planState", "pending") {
            self.store.change(id, |card| {
                unplanned(card);
                card.push(spoken("user", "Dismissed"));
            });
        } else {
            return Err(NO_PLAN.to_string());
        }
        self.unprototyped(id);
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
