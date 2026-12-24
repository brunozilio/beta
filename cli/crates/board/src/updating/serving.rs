use super::automatic::newer;
use super::{LAPSE, MINUTE, Phase, UNFINISHED, When, Wish};
use crate::board::Board;
use crate::machine::now;
use crate::routes::{Call, Refused, Told, refuse};
use crate::value::{object, string, text, whole};
use json::Value;

const FRESH: u64 = 5 * MINUTE;
const DAY: i64 = 24 * 60;
const FREE: [&str; 2] = ["POST /api/server/update/now", "DELETE /api/server/update"];
const HELD: &str = "The server is about to update; nothing can be changed for now.";
const UNREADY: &str = "This server updates from its own terminal.";
const ALONE: &str = "An update is already under way.";
const LATEST: &str = "This server is already up to date.";
const GONE: &str = "No update is waiting.";
const UNSAID: &str = "say whether the server updates by itself, and when: idle or night";

pub(crate) fn held_back(board: &Board, route: &str) -> Result<(), Refused> {
    let changes = !route.starts_with("GET ") && !FREE.contains(&route);
    match changes && board.locked() {
        true => Err(refuse(423, HELD)),
        false => Ok(()),
    }
}

impl Board {
    fn current(&self) -> String {
        let port = self.updating.port.get();
        port.map_or_else(
            || env!("CARGO_PKG_VERSION").to_string(),
            |port| port.current(),
        )
    }

    pub(crate) fn versioned(&self) -> Vec<(&'static str, Value)> {
        vec![
            ("version", string(self.current())),
            ("updating", self.updating_now()),
        ]
    }

    pub(super) fn asks_to_update(&self) -> Result<(), Refused> {
        let port = self.updating.port.get().filter(|port| port.ready());
        let port = port.ok_or_else(|| refuse(409, UNREADY))?;
        let mut held = self.updating.held();
        if held.phase != Phase::Quiet {
            return Err(refuse(409, ALONE));
        }
        if !newer(&held.newest, &port.current()) {
            return Err(refuse(409, LATEST));
        }
        held.tried(now());
        held.kept.save(&self.updating.file)?;
        held.began(now());
        drop(held);
        self.settles();
        let asked = port.ask();
        if asked.is_err() {
            self.updating.held().ended(UNFINISHED);
            self.settles();
        }
        Ok(asked?)
    }

    fn wished(&self, wish: Wish) -> Result<(), Refused> {
        let mut held = self.updating.held();
        if held.phase != Phase::Waiting {
            return Err(refuse(409, GONE));
        }
        if wish == Wish::Cancel {
            held.tried(now());
            held.kept.save(&self.updating.file)?;
            held.phase = Phase::Quiet;
            held.until = now() + LAPSE;
        }
        held.wish = wish;
        drop(held);
        self.settles();
        Ok(())
    }

    fn chooses(&self, body: &Value) -> Result<(), Refused> {
        let on = match body.get("on") {
            Some(Value::Bool(on)) => *on,
            _ => return Err(refuse(400, UNSAID)),
        };
        let mut held = self.updating.held();
        let mut kept = held.kept.clone();
        kept.on = on;
        if body.get("when").is_some() {
            let when = When::named(text(body, "when"));
            kept.when = when.ok_or_else(|| refuse(400, UNSAID))?;
        }
        let offset = whole(body, "offset").filter(|offset| offset.abs() <= DAY);
        kept.offset = offset.unwrap_or(kept.offset);
        kept.save(&self.updating.file)?;
        held.kept = kept;
        Ok(())
    }

    fn version_told(&self) -> Value {
        let ready = self.updating.port.get().is_some_and(|port| port.ready());
        let current = self.current();
        let held = self.updating.held();
        let next = match newer(&held.newest, &current) {
            true => string(&held.newest),
            false => Value::Null,
        };
        object(vec![
            ("version", string(&current)),
            ("next", next),
            ("news", Value::Array(held.news.iter().map(string).collect())),
            ("known", Value::Bool(!held.newest.is_empty())),
            ("unread", string(&held.unread)),
            ("problem", string(&held.problem)),
            ("ready", Value::Bool(ready)),
            (
                "command",
                string(format!("{} cloud update", sys::brand::name())),
            ),
            ("on", Value::Bool(held.kept.on)),
            ("when", string(held.kept.when.name())),
        ])
    }

    pub(crate) fn update_call(&self, call: &Call) -> Told {
        match call.route {
            "GET /api/server/updating" => return Ok(object(self.versioned())),
            "PUT /api/server/version" => self.chooses(&call.body)?,
            "POST /api/server/update" => self.asks_to_update()?,
            "POST /api/server/update/now" => self.wished(Wish::Hurry)?,
            "DELETE /api/server/update" => self.wished(Wish::Cancel)?,
            _ => {
                if self.updating.held().looked + FRESH < now() {
                    self.looks();
                }
            }
        }
        Ok(self.version_told())
    }
}
