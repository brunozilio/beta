use super::front::{object, text};
use super::{Asked, Format, hosted, printer};
use crate::app::plugins::Loaded;
use builtin::signin::Signins;
use builtin::store::JsonFiles;
use harness::{Parts, Session, Spent};
use json::Value;
use sdk::Plan;
use sdk::spend::{Call, Spend};
use std::io::Write;
use words::tr;

const ACCOUNTS: &str = "accounts";
const DAYS: i64 = 30;
const DAY: i64 = 24 * 60 * 60 * 1000;

pub fn asked(args: &[String]) -> Result<Option<String>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [ACCOUNTS] => Ok(Some(words::code().to_string())),
        [ACCOUNTS, language] if !language.starts_with('-') => Ok(Some(language.to_string())),
        [ACCOUNTS, ..] => Err(tr!(
            "{} accounts [language] prints, as JSON, how much of its plan each connected account used and what it spent in the last 30 days.",
            sys::brand::name()
        )),
        _ => Ok(None),
    }
}

fn number(value: f64) -> Value {
    Value::Number(value)
}

fn optional(value: Option<&str>) -> Value {
    value.map_or(Value::Null, text)
}

fn windows(plan: &Plan) -> Value {
    let each = plan.windows.iter().map(|window| {
        object(vec![
            ("label", text(&window.label)),
            ("used", number(window.used_percent)),
            ("resets", optional(window.resets_at.as_deref())),
        ])
    });
    Value::Array(each.collect())
}

fn account((id, label): (&str, &str), read: &Result<Plan, String>, spent: &Spent) -> Value {
    let mut fields = vec![
        ("id", text(id)),
        ("label", text(label)),
        ("calls", number(spent.calls as f64)),
        ("input", number(spent.prompt() as f64)),
        ("output", number(spent.output as f64)),
        ("cost", spent.cost.map_or(Value::Null, number)),
        ("credits", spent.credits.map_or(Value::Null, number)),
    ];
    match read {
        Ok(plan) => fields.extend([
            ("plan", optional(plan.plan.as_deref())),
            ("windows", windows(plan)),
        ]),
        Err(problem) => fields.push(("error", text(problem))),
    }
    object(fields)
}

fn calls(kept: &JsonFiles, since: i64) -> Vec<Call> {
    let all = kept.conversations().into_iter();
    all.flat_map(|id| kept.calls(&id))
        .filter(|call| call.at >= since)
        .collect()
}

fn spent(calls: &[Call], id: &str) -> Spent {
    let mut spend = Spend::default();
    let own = |call: &&Call| call.model.split(':').next() == Some(id);
    for call in calls.iter().filter(own) {
        spend.record(call.clone());
    }
    spend.total()
}

fn limits(session: &mut Session, id: &str, language: &str) -> Result<Plan, String> {
    session.relist(id)?;
    session.plan_limits_of(id, language)
}

pub fn run(loaded: Loaded, language: &str) -> Result<(), String> {
    let quiet = Asked {
        format: Format::Jsonl,
        ..Asked::default()
    };
    let printer = printer(&quiet);
    hosted(loaded, &quiet, &printer, |loaded, host, _| {
        let signins = Signins::load(host.config.as_ref(), host.lent.vault, host.env)?;
        let parts = Parts {
            providers: signins.instances(loaded.providers)?,
            agents: builtin::agents::all(),
            tools: Vec::new(),
            skills: Vec::new(),
            models: None,
            agent_options: Vec::new(),
            agent_about: None,
            hooks: Vec::new(),
        };
        let mut session = Session::open(parts, &host.core)?;
        let kept = builtin::store::kept(host.lent.files, &host.home);
        let calls = calls(&kept, host.clock.now_ms() - DAYS * DAY);
        let connected = signins.listed().into_iter().filter(|each| each.connected);
        let each = connected.map(|each| {
            let provider = signins.provider(each.info.id);
            let silent = provider.is_ok_and(|each| each.plan_limits().is_none());
            let read = match silent {
                true => Ok(Plan::default()),
                false => limits(&mut session, each.info.id, language),
            };
            let named = (each.info.id, each.info.label);
            account(named, &read, &spent(&calls, each.info.id))
        });
        let all = object(vec![(ACCOUNTS, Value::Array(each.collect()))]);
        writeln!(std::io::stdout(), "{}", all.to_json()).map_err(|error| error.to_string())
    })
}

#[cfg(test)]
mod tests;
