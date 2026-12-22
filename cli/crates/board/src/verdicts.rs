use crate::card::Card;
use crate::tested::GATE;
use crate::value::{list, object, text};
use json::Value;

pub const FIELD: &str = "ran";
const WIDEST: &str = "widest";
const FAILING: &str = "failing";
const MOST: usize = 20;

fn count(tests: &Value, name: &str) -> f64 {
    tests.get(name).and_then(Value::as_f64).unwrap_or(0.0)
}

fn wide(tests: &Value) -> f64 {
    count(tests, "wide")
}

fn sum(tests: &Value) -> f64 {
    count(tests, "passed") + count(tests, "failed")
}

fn fine(tests: &Value) -> bool {
    tests.get("ok") == Some(&Value::Bool(true))
}

fn alike(one: &Value, other: &Value) -> bool {
    text(one, "command") == text(other, "command")
}

fn of_one_job(one: &Value, other: &Value) -> bool {
    let same = |name: &str| one.get(name) == other.get(name);
    alike(one, other) && one.get("job").is_some() && same("job") && same("ok")
}

fn fuller(new: Value, kept: &Value) -> Value {
    let less = new.get("passed").is_none() && kept.get("passed").is_some();
    match less && of_one_job(&new, kept) {
        true => kept.clone(),
        false => new,
    }
}

fn answers(passed: &Value, failed: &Value) -> bool {
    let tool = |tests: &Value| text(tests, "command").split(' ').next().map(str::to_string);
    let whole = wide(passed) >= GATE as f64;
    let wider = wide(passed) > wide(failed) && tool(passed) == tool(failed);
    alike(passed, failed) || whole || wider
}

fn widest(new: &Value, kept: &Value) -> bool {
    if alike(new, kept) {
        return true;
    }
    if wide(new) != wide(kept) {
        return wide(new) > wide(kept);
    }
    wide(new) >= GATE as f64 || sum(new) >= sum(kept)
}

pub fn told(card: &mut Card, found: Value, read: bool) {
    let before = card.0.get(FIELD).cloned().unwrap_or(Value::Null);
    let mut full = before.get(WIDEST).cloned();
    let mut failing = list(&before, FAILING).to_vec();
    let mut all = full.iter_mut().chain(failing.iter_mut());
    let known = all.find(|kept| read && of_one_job(&found, kept));
    if let Some(kept) = known {
        *kept = fuller(found, kept);
    } else {
        let again = failing.iter().find(|kept| alike(&found, kept)).cloned();
        failing.retain(|kept| !alike(&found, kept) && !(fine(&found) && answers(&found, kept)));
        if !fine(&found) {
            let found = found.clone();
            failing.push(again.map_or(found.clone(), |kept| fuller(found, &kept)));
        }
        full = match full {
            Some(kept) if !widest(&found, &kept) => Some(kept),
            Some(kept) => Some(fuller(found, &kept)),
            None => Some(found),
        };
    }
    if failing.len() > MOST {
        failing.remove(0);
    }
    let shown = failing.last().cloned().or_else(|| full.clone());
    card.set("tests", shown.unwrap_or(Value::Null));
    let kept = vec![
        (WIDEST, full.unwrap_or(Value::Null)),
        (FAILING, Value::Array(failing)),
    ];
    card.set(FIELD, object(kept));
}
