use crate::showing::left_out;
use crate::value::{figure, object, string};
use json::Value;
use runs::{GATE, Run};
use sdk::cut::wrong;

mod runs;

const SUITES: [[&str; 2]; 2] = [["Test", "Suites"], ["Test", "Files"]];
const CARGO: [&str; 2] = ["test", "result:"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counted {
    pub passed: Option<u64>,
    pub failed: Option<u64>,
}

fn number(word: &str) -> Option<u64> {
    let whole = word.trim_matches(|each: char| "(),;:|[]".contains(each));
    let digits = whole.bytes().all(|each| each.is_ascii_digit());
    digits.then(|| whole.parse().ok()).flatten()
}

fn kind(word: &str) -> Option<bool> {
    let word = word.trim_matches(|each: char| !each.is_alphabetic());
    match word.to_lowercase().as_str() {
        "passed" | "passing" | "pass" => Some(true),
        "failed" | "failing" | "fail" => Some(false),
        _ => None,
    }
}

fn add(counted: &mut Counted, passed: bool, count: u64) {
    let slot = if passed {
        &mut counted.passed
    } else {
        &mut counted.failed
    };
    *slot = Some(slot.unwrap_or(0) + count);
}

pub fn line(text: &str) -> Counted {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut counted = Counted::default();
    for pair in words.windows(2) {
        if let (Some(count), Some(passed)) = (number(pair[0]), kind(pair[1])) {
            add(&mut counted, passed, count);
        } else if let (true, Some(count)) = (matches!(pair[0], "pass" | "fail"), number(pair[1])) {
            add(&mut counted, pair[0] == "pass", count);
        }
    }
    counted
}

fn unnumbered(line: &str) -> &str {
    let digits = line.trim_start_matches(|each: char| each.is_ascii_digit());
    match digits.strip_prefix([':', '-']) {
        Some(rest) if digits.len() < line.len() => rest,
        _ => line,
    }
}

fn summed(line: &str) -> bool {
    line.split_whitespace().take(2).eq(CARGO)
}

fn cargo(output: &str) -> Option<Counted> {
    let mut whole = Counted::default();
    let lines = output.lines().map(unnumbered).filter(|each| summed(each));
    for each in lines {
        let counted = line(each);
        add(&mut whole, true, counted.passed.unwrap_or(0));
        add(&mut whole, false, counted.failed.unwrap_or(0));
    }
    whole.passed.is_some().then_some(whole)
}

pub fn counted(output: &str) -> Option<Counted> {
    if let Some(whole) = cargo(output) {
        return Some(whole);
    }
    let lines: Vec<&str> = output.lines().collect();
    let found = lines.iter().rposition(|each| line(each).passed.is_some())?;
    let mut counted = line(lines[found]);
    if counted.failed.is_none() {
        let after = lines[found + 1..].iter().map(|each| line(each).failed);
        counted.failed = after.flatten().next();
    }
    Some(counted)
}

fn others(output: &str) -> usize {
    let said = |each: &&str| {
        let lead = || each.split([' ', ':']).filter(|word| !word.is_empty());
        let suite = SUITES.iter().any(|suite| lead().take(2).eq(*suite));
        !suite && !summed(unnumbered(each)) && line(each).passed.is_some()
    };
    output.lines().filter(said).count()
}

fn total(run: &Run, output: &str, whole: bool) -> bool {
    let summed = output.lines().any(|each| summed(unnumbered(each)));
    if !summed && run.wide < GATE {
        return true;
    }
    let cut = !whole || output.lines().any(left_out);
    let limited = run.most.is_some_and(|most| output.lines().count() >= most);
    let apart = if summed { 0 } else { 1 };
    !cut && !limited && (run.wide < GATE || others(output) <= apart)
}

fn status(run: &Run, output: &str, ok: bool) -> Option<bool> {
    if let Some(lead) = &run.asked {
        let said = output
            .lines()
            .find_map(|each| each.strip_prefix(lead.as_str()));
        let digits: String = said?.chars().take_while(char::is_ascii_digit).collect();
        return digits.parse::<u8>().ok().map(|status| status == 0);
    }
    run.alone.then_some(ok)
}

fn judged(run: &Run, (output, ok): (&str, bool), whole: bool) -> Option<(bool, Option<Counted>)> {
    let seen = counted(output);
    let failed = seen.and_then(|seen| seen.failed).unwrap_or(0) > 0;
    let known = seen.filter(|_| total(run, output, whole));
    let ended = status(run, output, ok);
    let some = |seen: &Counted| seen.passed.unwrap_or(0) + seen.failed.unwrap_or(0) > 0;
    if failed {
        return Some((false, known));
    }
    match (known, ended) {
        (_, Some(false)) if run.known || seen.is_some() => Some((false, None)),
        (Some(counts), _) => some(&counts).then_some((ok, known)),
        (None, Some(true)) => run.known.then_some((true, None)),
        (None, None) => {
            let clean = ok && !output.lines().any(wrong);
            seen.filter(|_| clean).map(|_| (true, None))
        }
        _ => None,
    }
}

pub fn outcome(command: &str, (output, ok): (&str, bool), whole: bool) -> Option<Value> {
    let run = runs::run(command)?;
    let (fine, counts) = judged(&run, (output, ok), whole)?;
    let mut fields = Vec::new();
    if let Some(counts) = counts {
        fields.push(("passed", figure(counts.passed.unwrap_or(0))));
        fields.push(("failed", figure(counts.failed.unwrap_or(0))));
    }
    fields.extend([
        ("ok", Value::Bool(fine)),
        ("command", string(&run.command)),
        ("wide", figure(run.wide)),
    ]);
    Some(object(fields))
}

fn sum(tests: &Value) -> f64 {
    let count = |name: &str| tests.get(name).and_then(Value::as_f64).unwrap_or(0.0);
    count("passed") + count("failed")
}

pub fn replaces(new: &Value, kept: &Value) -> bool {
    let wide = |tests: &Value| tests.get("wide").and_then(Value::as_f64).unwrap_or(0.0);
    let same = |name: &str| new.get(name) == kept.get(name);
    if same("command") {
        let less = new.get("passed").is_none() && kept.get("passed").is_some();
        return !(less && same("ok") && same("job") && new.get("job").is_some());
    }
    if wide(new) != wide(kept) {
        return wide(new) > wide(kept);
    }
    wide(new) >= GATE as f64 || sum(new) >= sum(kept)
}

#[cfg(test)]
mod tests;
