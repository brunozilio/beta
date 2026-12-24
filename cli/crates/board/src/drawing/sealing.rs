use super::{FILE, LEFT, PICKS, answers, aside, input, keep, left, lines, named, on, picks, tied};
use crate::asks::{self, Answered};
use crate::card::Card;
use crate::value::{list, object, set, string, text, within};
use json::Value;

pub fn given(card: &Card, ask: &Value, words: &str) -> Result<Answered, String> {
    let body = object(vec![("answers", answers(card, ask, words))]);
    Ok(Answered {
        words: Some(words.to_string()),
        ..asks::answered(ask, &body)?
    })
}

pub(super) fn in_front(card: &Card, id: &str) -> bool {
    let waits = |ask: &&Value| {
        text(ask, "kind") == "ask"
            && text(ask, "status") == "pending"
            && text(ask, "ask") != "review"
    };
    let front = card.items().iter().rev().find(waits);
    front.is_some_and(|ask| text(ask, FILE) == id)
}

pub fn fits(card: &Card, ask: &Value, reply: &Answered) -> bool {
    let typed = reply.words.as_ref().is_some_and(|words| !words.is_empty());
    !typed || in_front(card, text(ask, FILE))
}

pub struct Seal {
    before: Vec<Option<usize>>,
    after: Vec<Option<usize>>,
    left: bool,
}

pub fn sealed(card: &mut Card, ask: &Value, reply: &mut Answered) -> Option<Seal> {
    let own = tied(card.items(), ask)?;
    let (before, left) = (picks(own), left(own));
    let now = reply.words.as_ref().map(|words| given(card, ask, words));
    if let Some(Ok(now)) = now {
        *reply = now;
    }
    trades(card, ask, &mut reply.reply);
    answered(card, ask, &reply.reply);
    noted(card, ask);
    if untold(&reply.reply) {
        card.sign(text(ask, "id"), vec![(PICKS, Value::Array(Vec::new()))]);
    }
    let after = picks(tied(card.items(), ask)?);
    Some(Seal {
        before,
        after,
        left,
    })
}

pub fn unsealed(card: &mut Card, ask: &Value, seal: Option<Seal>) {
    let Some(seal) = seal else {
        return;
    };
    on(card, text(ask, FILE), |item| {
        let sent = seal.before.iter().zip(&seal.after);
        let each = picks(item).into_iter().zip(sent);
        let back = each.map(|(now, (before, after))| if now == *after { *before } else { now });
        keep(item, &back.collect::<Vec<_>>());
        if let Some(input) = within(item, "input") {
            set(input, LEFT, Value::Bool(seal.left));
        }
    });
}

pub(super) fn noted(card: &mut Card, ask: &Value) -> Option<String> {
    let item = tied(card.items(), ask)?;
    let said = lines(item).join("\n");
    let sent = Value::Array(input(item, PICKS).to_vec());
    card.sign(text(ask, "id"), vec![(PICKS, sent)]);
    Some(said)
}

pub(super) fn leaving<'a>(card: &'a Card, item: &Value) -> Option<&'a Value> {
    let own = |ask: &&Value| text(ask, "kind") == "ask" && text(ask, FILE) == text(item, "id");
    let ask = card.items().iter().rev().find(own)?;
    let leaves = text(ask, "status") == "answered" && ask.get("settled").is_none();
    leaves.then_some(ask)
}

pub(super) fn carried(card: &Card, ask: &Value, (at, option): (usize, usize)) -> Option<bool> {
    let id = text(ask, "id");
    let mut items = card.items().iter();
    let told = items.find(|item| text(item, "id") == id && text(item, "status") == "answered");
    let Some(told) = told else {
        return Some(false);
    };
    told.get("settled")?;
    let own = Value::Number(option as f64);
    Some(list(told, PICKS).get(at) == Some(&own))
}

pub(super) fn reopened(card: &mut Card, ask: &Value) {
    let id = text(ask, "id");
    let over = |item: &Value| text(item, "id") == id && text(item, "status") == "expired";
    if !card.items().iter().any(over) {
        return;
    }
    let last = list(ask, "questions").last();
    let name = last.map_or("", |question| text(question, "header"));
    on(card, text(ask, FILE), |item| {
        let mut decisions = input(item, "decisions").iter();
        let at = decisions.position(|decision| text(decision, "name") == name);
        let mut picks = picks(item);
        if let Some(at) = at {
            picks[at] = None;
        }
        keep(item, &picks);
    });
}

fn untold(reply: &[(&'static str, Value)]) -> bool {
    let given = reply.iter().find(|(name, _)| *name == "answers");
    let rows = given.and_then(|(_, rows)| rows.as_array());
    let empty = |row: &Value| row.as_array().is_none_or(<[Value]>::is_empty);
    rows.is_none_or(|rows| rows.iter().all(empty))
}

pub(super) fn trades(card: &Card, ask: &Value, reply: &mut [(&'static str, Value)]) {
    let Some(item) = tied(card.items(), ask).filter(|_| !untold(reply)) else {
        return;
    };
    let given = reply.iter_mut().find(|(name, _)| *name == "answers");
    let Some((_, Value::Array(given))) = given else {
        return;
    };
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
            let offered = |each: &Value| options.iter().position(|option| option == each);
            picks[at] = said.iter().find_map(offered);
        }
        keep(item, &picks);
        aside(item);
    });
}
