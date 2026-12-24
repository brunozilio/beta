use crate::card::Card;
use crate::value::{list, object, set, string, text, whole, within};
use json::Value;
use toolbox::drawing::{Drawing, TOOL};

mod keeping;
mod serving;

pub const OPEN: &str = "pick what is still open in the drawing before accepting the plan";
const FILE: &str = "drawing";
const ASKS: &str = "asks";
const PICKS: &str = "picks";
const PICKED: &str = "picked";
const LEFT: &str = "left";

pub fn is(item: &Value) -> bool {
    text(item, "kind") == "tool" && text(item, "name") == TOOL
}

fn input<'a>(item: &'a Value, name: &str) -> &'a [Value] {
    item.get("input").map_or(&[], |input| list(input, name))
}

fn file(item: &Value) -> &str {
    item.get("input").map_or("", |input| text(input, FILE))
}

fn refused(item: &Value) -> bool {
    text(item, "status") == "failed" && item.get("ok").is_some()
}

pub fn latest(card: &Card) -> Option<&Value> {
    let mut items = card.items().iter().rev();
    items.find(|item| is(item) && !file(item).is_empty() && !refused(item))
}

fn summed(name: &str, drawing: &Drawing) -> Value {
    let figure = |size: usize| Value::Number(size as f64);
    let decisions = drawing.decisions.iter().map(|decision| {
        let options = decision.options.iter().map(|idea| string(&idea.name));
        object(vec![
            ("name", string(&decision.name)),
            ("options", Value::Array(options.collect())),
        ])
    });
    object(vec![
        (FILE, string(name)),
        ("width", figure(drawing.width)),
        ("height", figure(drawing.height)),
        ("decisions", Value::Array(decisions.collect())),
    ])
}

fn picks(item: &Value) -> Vec<Option<usize>> {
    let kept = input(item, PICKS);
    let pick = |at: usize| {
        kept.get(at)
            .and_then(Value::as_f64)
            .map(|pick| pick as usize)
    };
    (0..input(item, "decisions").len()).map(pick).collect()
}

fn keep(item: &mut Value, picks: &[Option<usize>]) {
    let each = |pick: &Option<usize>| pick.map_or(Value::Null, |at| Value::Number(at as f64));
    let kept = Value::Array(picks.iter().map(each).collect());
    if let Some(input) = within(item, "input") {
        set(input, PICKS, kept);
    }
}

fn on<T>(card: &mut Card, id: &str, work: impl FnOnce(&mut Value) -> T) -> Option<T> {
    card.items_with(|items| {
        let mut own = items.iter_mut().filter(|item| text(item, "id") == id);
        own.next().map(work)
    })
}

fn complete(item: &Value) -> bool {
    picks(item).iter().all(Option::is_some)
}

fn left(item: &Value) -> bool {
    let input = item.get("input");
    input.is_some_and(|input| input.get(LEFT) == Some(&Value::Bool(true)))
}

pub fn open(card: &Card) -> bool {
    let waits = |item: &Value| asking(card, item).is_some();
    latest(card).is_some_and(|item| !complete(item) && !left(item) && waits(item))
}

fn named(decision: &Value, at: usize) -> &str {
    let option = list(decision, "options").get(at);
    option.and_then(Value::as_str).unwrap_or("")
}

fn lines(item: &Value) -> Vec<String> {
    let picks = picks(item);
    let each = input(item, "decisions").iter().zip(picks);
    each.filter_map(|(decision, pick)| Some(line(decision, pick?)))
        .collect()
}

fn line(decision: &Value, pick: usize) -> String {
    format!("{}: {}", text(decision, "name"), named(decision, pick))
}

fn decides(decision: &Value, question: &Value) -> bool {
    let options = list(decision, "options").iter().filter_map(Value::as_str);
    let choices = list(question, "choices").iter();
    text(question, "header") == text(decision, "name")
        && options.eq(choices.map(|choice| text(choice, "label")))
}

fn covers(item: &Value, questions: &[Value]) -> bool {
    let asks = input(item, ASKS);
    let named = |name: &Value| {
        let mut decisions = input(item, "decisions").iter();
        decisions.find(|decision| decision.get("name") == Some(name))
    };
    let mut each = asks.iter().map(named).zip(questions);
    !asks.is_empty()
        && asks.len() == questions.len()
        && each.all(|(own, question)| own.is_some_and(|own| decides(own, question)))
}

pub fn asked(items: &[Value], event: &Value) -> Option<Value> {
    if text(event, "tool") != TOOL {
        return None;
    }
    let questions = list(event, "questions");
    let own = |item: &&Value| is(item) && unasked(items, item) && covers(item, questions);
    items.iter().rev().find(own)?.get("id").cloned()
}

fn unasked(items: &[Value], item: &Value) -> bool {
    let mut asks = items.iter().filter(|each| text(each, "kind") == "ask");
    text(item, "status") == "running" && !asks.any(|ask| text(ask, FILE) == text(item, "id"))
}

fn tied<'a>(items: &'a [Value], ask: &Value) -> Option<&'a Value> {
    let id = Some(text(ask, FILE)).filter(|id| !id.is_empty())?;
    let mut latest = items.iter().rev();
    latest.find(|item| is(item) && text(item, "id") == id)
}

pub fn told(items: &[Value], ask: &Value) -> Value {
    let mut told = ask.clone();
    if tied(items, ask).is_some_and(complete) {
        set(&mut told, PICKED, Value::Bool(true));
    }
    told
}

fn asking<'a>(card: &'a Card, item: &Value) -> Option<&'a Value> {
    let waits = |ask: &&Value| text(ask, "kind") == "ask" && text(ask, "status") == "pending";
    let mut asks = card.items().iter().rev().filter(waits);
    asks.find(|ask| text(ask, FILE) == text(item, "id"))
}

pub fn rests(card: &Card) -> bool {
    let waits = latest(card).is_some_and(|item| !complete(item) && asking(card, item).is_some());
    waits && card.is("state", "waiting")
}

pub fn woken(card: &mut Card, work: impl FnOnce(&mut Vec<Value>)) {
    let ask = latest(card).and_then(|item| asking(card, item));
    let ask = ask.map(|ask| text(ask, "id").to_string());
    card.items_with(work);
    if let Some(ask) = ask {
        card.mark(&ask, "pending", None);
    }
}

fn answers(card: &Card, ask: &Value, words: &str) -> Value {
    let Some(item) = card
        .items()
        .iter()
        .find(|item| text(item, "id") == text(ask, FILE))
    else {
        return Value::Null;
    };
    let (picks, mut words) = (picks(item), Some(words).filter(|words| !words.is_empty()));
    let decisions = input(item, "decisions");
    let each = list(ask, "questions").iter().map(|question| {
        let name = text(question, "header");
        let at = decisions.iter().position(|each| text(each, "name") == name);
        let pick = at.and_then(|at| Some(named(&decisions[at], picks.get(at).copied()??)));
        let given = pick.or_else(|| words.take());
        Value::Array(given.map(string).into_iter().collect())
    });
    let mut each: Vec<Value> = each.collect();
    if let (Some(words), Some(Value::Array(last))) = (words, each.last_mut()) {
        last.push(string(words));
    }
    Value::Array(each)
}

pub fn trades(card: &Card, ask: &Value, reply: &mut [(&'static str, Value)]) {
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

pub fn answered(card: &mut Card, ask: &Value, reply: &[(&'static str, Value)]) {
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

fn aside(item: &mut Value) {
    if !complete(item)
        && let Some(input) = within(item, "input")
    {
        set(input, LEFT, Value::Bool(true));
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Picked {
    said: String,
    changed: bool,
    complete: bool,
}

fn pick(item: &mut Value, (at, option): (usize, usize)) -> Result<Picked, String> {
    let decision = input(item, "decisions").get(at).cloned();
    let decision = decision.ok_or("name a decision of the drawing")?;
    if option >= list(&decision, "options").len() {
        return Err("name one of the options of that decision".to_string());
    }
    let mut picks = picks(item);
    let before = picks[at].replace(option);
    keep(item, &picks);
    let cut = text(item, "status") == "failed";
    let said = match cut || before.is_none() {
        true => lines(item).join("\n"),
        false => line(&decision, option),
    };
    Ok(Picked {
        said,
        changed: before != Some(option),
        complete: complete(item),
    })
}

fn numbered(body: &Value, name: &str) -> Option<usize> {
    usize::try_from(whole(body, name)?).ok()
}

#[cfg(test)]
mod tests;
