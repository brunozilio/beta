use super::front::{object, text};
use super::{Asked, Format, hosted, printer};
use crate::app::plugins::Loaded;
use builtin::signin::Signins;
use builtin::store::{JsonFiles, Source};
use commands::views::connectors::catalog::Catalog;
use harness::{Parts, Session, Spent};
use json::Value;
use sdk::spend::{Call, Spend};
use sdk::{Access, Info, Plan};
use std::io::Write;
use words::tr;

mod models;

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
            ("id", text(&window.id)),
            ("label", text(&window.label)),
            ("used", number(window.used_percent)),
            ("resets", optional(window.resets_at.as_deref())),
        ])
    });
    Value::Array(each.collect())
}

struct Named<'a> {
    info: &'a Info,
    connected: bool,
    from: Source,
}

fn from(source: Source) -> Value {
    text(match source {
        Source::Own => "own",
        Source::Server => "server",
    })
}

fn account(named: &Named, read: &Result<Plan, String>, spent: &Spent) -> Value {
    let mut fields = vec![
        ("id", text(named.info.id)),
        ("label", text(named.info.label)),
        ("keyed", Value::Bool(named.info.access == Access::Key)),
        ("connected", Value::Bool(named.connected)),
    ];
    if !named.connected {
        return object(fields);
    }
    fields.extend([
        ("from", from(named.from)),
        ("calls", number(spent.calls as f64)),
        ("input", number(spent.prompt() as f64)),
        ("output", number(spent.output as f64)),
        ("cost", spent.cost.map_or(Value::Null, number)),
        ("credits", spent.credits.map_or(Value::Null, number)),
    ]);
    match read {
        Ok(plan) => fields.extend([
            ("plan", optional(plan.plan.as_deref())),
            ("windows", windows(plan)),
        ]),
        Err(problem) => fields.push(("error", text(problem))),
    }
    object(fields)
}

fn tools(config: Option<&Value>, source: &dyn Fn(&str, &str) -> Source) -> Value {
    let listed = config.and_then(|config| config.get("connectors"));
    let listed = listed.and_then(Value::as_array).unwrap_or_default();
    let each = listed.iter().filter_map(|each| {
        let name = each.get("name")?.as_str()?;
        let kind = each.get("kind").and_then(Value::as_str).unwrap_or("rest");
        let source = from(source("connectors", name));
        let url = each.get("url").and_then(Value::as_str).unwrap_or_default();
        Some(object(vec![
            ("name", text(name)),
            ("kind", text(kind)),
            ("from", source),
            ("address", text(&address(url))),
        ]))
    });
    Value::Array(each.collect())
}

fn address(url: &str) -> String {
    let bare = url.split_once("://").map_or(url, |(_, rest)| rest);
    let bare = bare.split(['?', '#']).next().unwrap_or_default();
    let (host, path) = bare.split_once('/').unwrap_or((bare, ""));
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let path = path.trim_end_matches('/');
    match path.is_empty() {
        true => host.to_string(),
        false => format!("{host}/{path}"),
    }
}

fn catalog(catalog: &Catalog) -> Value {
    let each = catalog.presets.iter().map(|preset| {
        object(vec![
            ("name", text(&preset.name)),
            ("label", text(&preset.label)),
            ("mark", text(&preset.mark)),
        ])
    });
    Value::Array(each.collect())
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
        let person = crate::app::machine::personal();
        let store = person.map(|person| person.store(host.lent.files, &host.home));
        let source = |kind: &str, name: &str| {
            let found = store.as_ref().map(|store| store.source(kind, name));
            found.and_then(Result::ok).unwrap_or(Source::Server)
        };
        let each = signins.listed().into_iter().map(|each| {
            let id = each.info.id;
            let provider = signins.provider(id);
            let silent = provider.is_ok_and(|each| each.plan_limits().is_none());
            let read = match silent || !each.connected {
                true => Ok(Plan::default()),
                false => limits(&mut session, id, language),
            };
            let named = Named {
                info: &each.info,
                connected: each.connected,
                from: source("providers", id),
            };
            account(&named, &read, &spent(&calls, id))
        });
        let accounts = Value::Array(each.collect());
        let all = object(vec![
            (ACCOUNTS, accounts),
            ("tools", tools(host.config.as_ref(), &source)),
            ("catalog", catalog(&loaded.catalog)),
            (
                "roles",
                models::roles(&session, &loaded.brought.roles, language),
            ),
            ("models", models::offered(&mut session)),
        ]);
        writeln!(std::io::stdout(), "{}", all.to_json()).map_err(|error| error.to_string())
    })
}

#[cfg(test)]
mod tests;
