use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::resuming::mode_of;
use crate::routes::{Call, Refused, refuse};
use crate::runner::Runner;
use crate::settings::load;
use crate::value::{string, text};
use json::Value;

pub const FIELD: &str = "buildMode";
pub const ASK: &str = "default";
pub const EDIT: &str = "accept_edits";
pub const FREE: &str = "bypass";
const MODES: [&str; 3] = [ASK, EDIT, FREE];
const UNKNOWN: &str = "choose default, accept_edits or bypass";
pub const UNBOXED: &str = "this server runs commands without a sandbox; turn it on first";

pub fn named(given: &str) -> Option<&'static str> {
    MODES.into_iter().find(|mode| *mode == given)
}

pub fn chosen(card: &Card) -> Option<&'static str> {
    named(card.text(FIELD))
}

pub fn choose(card: &mut Card, mode: &'static str) {
    card.say(FIELD, mode);
    if mode == ASK {
        card.set("allowEdits", Value::Bool(false));
    }
    if (card.works() || card.is("state", "waiting")) && !card.is("mode", "plan") {
        card.say("mode", mode_of(card));
    }
}

pub fn started(body: &Value, sandboxed: bool) -> Option<(&'static str, Value)> {
    let mode = named(text(body, FIELD)).filter(|mode| sandboxed || *mode != FREE);
    mode.map(|mode| (FIELD, string(mode)))
}

impl Runner {
    pub(crate) fn moves(&self, id: &str, mode: &str) {
        let line = vec![("type", string("mode")), ("mode", string(mode))];
        if let Some(live) = self.live().get(id) {
            live.write(crate::dialogs::message(line));
        }
    }
}

impl Flow {
    pub(crate) fn sandboxed(&self) -> bool {
        load(&self.programs, &self.delivery.home, &self.data).sandboxed
    }

    pub(crate) fn mode(&self, card: &Card) -> &'static str {
        match mode_of(card) {
            FREE if !self.sandboxed() => EDIT,
            mode => mode,
        }
    }
}

impl Board {
    pub(crate) fn moded(&self, call: &Call) -> Result<(), Refused> {
        let Some(given) = call.body.get(FIELD) else {
            return Ok(());
        };
        let mode = given.as_str().and_then(named);
        let mode = mode.ok_or_else(|| refuse(400, UNKNOWN))?;
        if mode == FREE && !self.flow.sandboxed() {
            return Err(refuse(409, UNBOXED));
        }
        self.flow.store.change(call.id, |card| choose(card, mode));
        let card = self.flow.card(call.id)?;
        if mode_of(&card) == mode {
            self.flow.runner.moves(call.id, mode);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
