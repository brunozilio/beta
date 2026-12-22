use super::{Asked, Format, args, hosted, printer};
use crate::app::plugins::Loaded;
use builtin::hooks::guardrails;
use json::Value;
use sdk::ports::{Files, Random, Shell};
use std::io::Write;

const PROBE: &str = "probe";
const LONGEST: u64 = 50_000;

struct Place<'a> {
    home: &'a str,
    user: &'a str,
    root: &'a str,
}

pub fn asked(given: &[String]) -> Result<Option<Asked>, String> {
    let Some((PROBE, rest)) = given
        .split_first()
        .map(|(verb, rest)| (verb.as_str(), rest))
    else {
        return Ok(None);
    };
    let printed = ["-p", PROBE].map(str::to_string);
    let asked = args::asked(&[&printed[..], rest].concat())?;
    Ok(asked.map(|asked| Asked {
        format: Format::Jsonl,
        ..asked
    }))
}

fn write(place: &Place, files: &dyn Files, random: &dyn Random) -> Result<(), String> {
    let root = place.root;
    let path = format!("{root}/.{}-{PROBE}-{}", sys::brand::name(), random.token(8));
    guardrails::kept_from((place.home, place.user), files, (root, &path))?;
    files.write(&path, "")?;
    files.remove(&path)
}

fn run_one(root: &str, shell: &dyn Shell) -> Result<(), String> {
    let done = shell.run("true", root, LONGEST)?;
    match done.status {
        0 => Ok(()),
        status => Err(format!("{} (status {status})", done.text.trim())),
    }
}

fn told(write: Result<(), String>, run: Result<(), String>) -> Value {
    let said = |found: Result<(), String>| found.err().map_or(Value::Null, Value::String);
    let fields = [
        ("type", Value::String(PROBE.to_string())),
        ("write", said(write)),
        ("run", said(run)),
    ];
    let fields = fields.map(|(name, value)| (name.to_string(), value));
    Value::Object(fields.into_iter().collect())
}

pub fn run(loaded: Loaded, asked: &Asked) -> Result<(), String> {
    hosted(loaded, asked, &printer(asked), |_, host, _| {
        let lent = &host.core.lent;
        let user = host.env.var("HOME").unwrap_or_default();
        let place = Place {
            home: &host.home,
            user: &user,
            root: &host.core.root,
        };
        let line = told(
            write(&place, lent.files, host.core.random),
            run_one(place.root, lent.shell),
        );
        writeln!(std::io::stdout(), "{}", line.to_json()).map_err(|error| error.to_string())
    })
}

#[cfg(test)]
mod tests;
