use crate::card::{Card, item};
use crate::leading::{Led, built};
use crate::routes::{Refused, refuse};
use crate::value::{object, string, text};
use json::Value;

pub const NEEDS: &str = "needs";
pub const MODEL: &str = "model";
pub const NO_MODEL: &str = "choose a model for this task first";
const ACCOUNT: &str = "account";
const SERVED: &str = "served";
const OWN: &str = "own";
const SERVER: &str = "server";
const NONE: &str = "none";

pub fn modeled(card: &Card) -> Result<(), Refused> {
    match Led::of(card, built(card)).model.is_empty() {
        true => Err(refuse(400, NO_MODEL)),
        false => Ok(()),
    }
}

pub fn placeable(card: &Card, column: &str) -> Result<(), Refused> {
    match column == "planning" && card.is("column", "backlog") {
        true => modeled(card),
        false => Ok(()),
    }
}

pub fn told(card: &mut Card, event: &Value) {
    let (provider, from) = (text(event, "provider"), text(event, "from"));
    if provider.is_empty() || ![OWN, SERVER, NONE].contains(&from) {
        return;
    }
    if from == NONE {
        return card.say(NEEDS, &format!("{ACCOUNT}:{provider}"));
    }
    let before = card.0.get(SERVED).cloned().unwrap_or(Value::Null);
    let moved = text(&before, "provider") == provider && text(&before, "from") == OWN;
    if moved && from == SERVER {
        let fields = vec![
            ("text", string("Now on the server's account")),
            ("about", string(ACCOUNT)),
            ("provider", string(provider)),
        ];
        card.push(item("note", fields));
    }
    card.set(
        SERVED,
        object(vec![("provider", string(provider)), ("from", string(from))]),
    );
}

#[cfg(test)]
mod tests;
