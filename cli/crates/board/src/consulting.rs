use crate::board::Board;
use crate::card::Card;
use crate::catalog::{self, Effect, Group, Tool};
use crate::interrupted::unasked;
use crate::offering::Scope;
use crate::people::Person;
use crate::supervising;
use crate::value::{object, string, text, whole};
use json::Value;
use std::sync::Arc;
use std::thread;

const ACT: &str = "act";
const NOBODY: &str = "nobody who still has access asked for this turn, so the board tells it nothing; the person can send a message to the task and ask again";
const OWN: &str = "this is the task you are working on; the person changes it on the board";
const READ: &str = "get_task";
const APART: &str = "is not one an agent may use here; leave tool out to list those it may, and ask the person to do the rest on the board";

fn acts(tool: &Tool) -> bool {
    (tool.group, tool.effect) == (Group::Work, Effect::Changes)
}

fn scope(id: &str, group: Group) -> Scope {
    Scope {
        groups: vec![group],
        squad: None,
        address: String::new(),
        client: ["task", id].join(" "),
    }
}

impl Board {
    fn reads_source(&self, card: &Card, event: &Value, given: &Value) -> bool {
        let reads = text(event, "kind") != ACT && text(event, "tool") == READ;
        reads && unasked(card) && supervising::source(self, card, text(given, "id"))
    }

    pub(crate) fn consult(&self, id: &str, event: &Value) -> Result<Value, String> {
        let card = self.flow.card(id)?;
        let nothing = object(Vec::new());
        let given = event.get("arguments").unwrap_or(&nothing);
        let name = text(event, "tool");
        let by = match self.flow.asking_now(&card) {
            Some(by) => by,
            None if self.reads_source(&card, event, given) => {
                return self.used(&Person::server(), &scope(id, Group::See), (READ, given));
            }
            None => return Err(NOBODY.to_string()),
        };
        if text(event, "kind") != ACT {
            let scope = scope(id, Group::See);
            return match name {
                "" => Ok(Value::Array(self.tools(&by, &scope))),
                name => self.used(&by, &scope, (name, given)),
            };
        }
        let scope = scope(id, Group::Work);
        if name.is_empty() {
            return Ok(Value::Array(self.changing(&by, &scope, acts)));
        }
        if !catalog::named(name).is_some_and(|(_, tool)| acts(tool)) {
            return Err(format!("{name} {APART}"));
        }
        if text(given, "id") == id {
            return Err(OWN.to_string());
        }
        self.used(&by, &scope, (name, given))
    }

    pub(crate) fn consulted(self: &Arc<Self>, id: &str, event: &Value) {
        let Some(number) = whole(event, "id") else {
            return;
        };
        let (board, id, event) = (Arc::clone(self), id.to_string(), event.clone());
        thread::spawn(move || {
            let told = match board.consult(&id, &event) {
                Ok(told) => ("told", told),
                Err(why) => ("error", string(why)),
            };
            let reply = vec![("type", string("board")), told];
            board.flow.runner.answer(&id, number, reply);
        });
    }
}
