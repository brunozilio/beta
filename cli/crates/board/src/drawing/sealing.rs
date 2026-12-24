use super::{FILE, answers, aside, input, keep, named, on, picks, tied};
use crate::asks::{self, Answered};
use crate::card::Card;
use crate::value::{list, object, set, string, text};
use json::Value;

pub fn given(card: &Card, ask: &Value, words: &str) -> Result<Answered, String> {
    let body = object(vec![("answers", answers(card, ask, words))]);
    Ok(Answered {
        words: Some(words.to_string()),
        ..asks::answered(ask, &body)?
    })
}

pub struct Seal {
    before: Value,
    after: Value,
}

pub fn sealed(card: &mut Card, ask: &Value, reply: &mut Answered) -> Option<Seal> {
    let kept = |card: &Card| tied(card.items(), ask)?.get("input").cloned();
    let before = kept(card)?;
    let now = reply.words.as_ref().map(|words| given(card, ask, words));
    if let Some(Ok(now)) = now {
        *reply = now;
    }
    trades(card, ask, &mut reply.reply);
    answered(card, ask, &reply.reply);
    let after = kept(card)?;
    Some(Seal { before, after })
}

pub fn unsealed(card: &mut Card, ask: &Value, seal: Option<Seal>) {
    let Some(Seal { before, after }) = seal else {
        return;
    };
    on(card, text(ask, FILE), |item| {
        if item.get("input") == Some(&after) {
            set(item, "input", before);
        }
    });
}

pub(super) fn trades(card: &Card, ask: &Value, reply: &mut [(&'static str, Value)]) {
    let Some(item) = tied(card.items(), ask) else {
        return;
    };
    let given = reply.iter_mut().find(|(name, _)| *name == "answers");
    let Some((_, Value::Array(given))) = given else {
        return;
    };
    let empty = |row: &Value| row.as_array().is_none_or(|row| row.is_empty());
    if given.iter().all(empty) {
        return;
    }
    let asks = list(ask, "questions");
    let open = |name: &str| asks.iter().any(|each| text(each, "header") == name);
    for (decision, pick) in input(item, "decisions").iter().zip(picks(item)) {
        let name = text(decision, "name");
        if let Some(at) = pick.filter(|at| *at > 0 && !open(name)) {
            let row = vec![string(name), string(named(decision, at))];
            given.push(Value::Array(row));
        }
    }
}

pub(super) fn answered(card: &mut Card, ask: &Value, reply: &[(&'static str, Value)]) {
    let id = text(ask, FILE).to_string();
    let given = reply.iter().find(|(name, _)| *name == "answers");
    let (Some((_, given)), false) = (given, id.is_empty()) else {
        return;
    };
    let given = given.as_array().unwrap_or_default();
    on(card, &id, |item| {
        let decisions = input(item, "decisions").to_vec();
        let mut picks = picks(item);
        for (question, given) in list(ask, "questions").iter().zip(given) {
            let name = text(question, "header");
            let Some(at) = decisions.iter().position(|each| text(each, "name") == name) else {
                continue;
            };
            let options = list(&decisions[at], "options");
            let said = given.as_array().unwrap_or_default();
            picks[at] = options.iter().position(|option| said.contains(option));
        }
        keep(item, &picks);
        aside(item);
    });
}
