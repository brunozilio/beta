use crate::card::Card;
use crate::drawing::picture;
use crate::value::{holds, list, object, set, string, within};
use json::Value;
use toolbox::screens::screen;

const PICKED: &str = "picked";
const CAPTURES: &str = "captures";

fn shows(capture: &Value) -> bool {
    capture
        .get("after")
        .is_some_and(|after| *after != Value::Null)
}

fn screens(cluster: &Value) -> bool {
    let mut files = list(cluster, "files").iter().filter_map(Value::as_str);
    !holds(cluster.get("other")) && files.any(screen)
}

pub fn beside(card: &Card, (clusters, start): (&mut [Value], usize)) {
    let Some(name) = picture(card) else {
        return;
    };
    let captured = |cluster: &Value| list(cluster, CAPTURES).iter().any(shows);
    let found = clusters.iter().position(captured);
    let found = found.or_else(|| clusters.iter().position(screens));
    let Some(cluster) = clusters.get_mut(found.unwrap_or(start)) else {
        return;
    };
    let Some(Value::Array(captures)) = within(cluster, CAPTURES) else {
        return;
    };
    match captures.iter_mut().find(|capture| shows(capture)) {
        Some(capture) => set(capture, PICKED, string(&name)),
        None => captures.push(object(vec![
            (PICKED, string(&name)),
            ("caption", string("")),
        ])),
    }
}

#[cfg(test)]
mod tests;
