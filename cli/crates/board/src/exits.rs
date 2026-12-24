use crate::background::{EXITED, read, reads};
use crate::events::expire;
use crate::outline::reread;
use crate::showing::EXIT;
use crate::value::{cut, set, string, text};
use json::Value;
use sdk::cut::wrong;
use toolbox::ansi::strip;
use toolbox::shell::{Quiet, missing, quiet};

const LONGEST: usize = 300;

fn status(output: &str, lead: &str) -> Option<i64> {
    let first = output.lines().next()?.strip_prefix(lead)?;
    first.trim_end_matches(':').parse().ok()
}

fn named(found: Quiet) -> &'static str {
    match found {
        Quiet::Nothing => "nothing",
        Quiet::Differs => "differs",
        Quiet::Untrue => "untrue",
    }
}

pub fn quieted(status: i64, (command, printed): (&str, &str)) -> Option<&'static str> {
    let calm = (status == 1).then(|| quiet(command, &strip(printed), wrong));
    calm.flatten().map(named)
}

fn told(item: &mut Value, status: i64, (command, printed): (&str, &str)) -> bool {
    set(item, "exit", Value::Number(status as f64));
    if let Some(found) = quieted(status, (command, printed)) {
        set(item, "quiet", string(found));
        return true;
    }
    let printed = strip(printed);
    let mut lines = printed.lines().rev().map(str::trim);
    let framed = |line: &str| line.starts_with("... ");
    if let Some(why) = lines.find(|line| wrong(line) && !framed(line)) {
        set(item, "why", string(cut(why, LONGEST)));
    }
    false
}

fn missed(item: &mut Value) {
    let command = item.get("input").map_or("", |input| text(input, "command"));
    let printed = strip(text(item, "output"));
    let name = missing(command, &printed).map(str::to_string);
    if let Some(name) = name {
        set(item, "missing", string(name));
    }
}

pub fn judge(item: &mut Value) {
    if text(item, "name") != "Bash" {
        return;
    }
    if text(item, "status") == "done" && item.get("missing").is_none() {
        return missed(item);
    }
    if text(item, "status") != "failed" {
        return;
    }
    let output = text(item, "output").to_string();
    let Some(status) = status(&output, EXIT) else {
        return;
    };
    let input = item.get("input");
    let command = input.map_or("", |input| text(input, "command")).to_string();
    let printed = output.split_once('\n').map_or("", |(_, printed)| printed);
    if told(item, status, (&command, printed)) {
        set(item, "status", string("done"));
    }
}

fn judge_read(items: &mut [Value]) {
    let Some(last) = items.last().filter(|last| reads(last).is_some()) else {
        return;
    };
    let Some(status) = status(text(last, "output"), EXITED).filter(|status| *status != 0) else {
        return;
    };
    let Some((command, printed, _)) = read(items) else {
        return;
    };
    if let Some(last) = items.last_mut() {
        told(last, status, (&command, &printed));
    }
}

pub fn polled(items: &mut [Value]) {
    if let Some(at) = items.iter().rposition(|item| reads(item).is_some()) {
        judge_read(&mut items[..=at]);
    }
}

pub fn calm(item: &Value) -> bool {
    !text(item, "quiet").is_empty()
}

pub fn settled(items: &mut [Value]) {
    expire(items);
    reread(items);
    judged(items);
}

fn judged(items: &mut [Value]) {
    for at in 0..items.len() {
        judge(&mut items[at]);
        if items[at].get("exit").is_none() {
            judge_read(&mut items[..=at]);
        }
    }
}

#[cfg(test)]
mod tests;
