use super::front::{object, text};
use super::{Asked, Format, hosted, printer};
use crate::app::plugins::Loaded;
use builtin::signin::{Listed, Signins};
use builtin::store::{JsonFiles, Source};
use builtin::tools::connector::granted::Grants;
use commands::Host;
use commands::views::connectors::catalog::{Catalog, Preset};
use harness::{Parts, Session, Spent};
use json::Value;
use sdk::spend::{Call, Spend};
use sdk::{Access, Info, Plan};
use std::io::Write;
use std::thread;
use words::tr;

const ACCOUNTS: &str = "accounts";
const LISTED: &str = "listed";
const STOPPED: &str = "reading the plan stopped unexpectedly; try again";
const DAYS: i64 = 30;
const DAY: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, PartialEq, Eq)]
pub struct Wanted {
    language: String,
    listed: bool,
}

pub fn asked(args: &[String]) -> Result<Option<Wanted>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let wanted = |language: &str, listed| {
        Ok(Some(Wanted {
            language: language.to_string(),
            listed,
        }))
    };
    match words.as_slice() {
        [ACCOUNTS] => wanted(words::code(), false),
        [ACCOUNTS, language] if !language.starts_with('-') => wanted(language, false),
        [ACCOUNTS, language, LISTED] if !language.starts_with('-') => wanted(language, true),
        [ACCOUNTS, ..] => Err(tr!(
            "{} accounts [language] [listed] prints, as JSON, how much of its plan each connected account used and what it spent in the last 30 days; with listed, only which accounts and tools are connected, without asking any provider.",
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

type Limits = Result<Plan, String>;

struct Named<'a> {
    info: &'a Info,
    connected: bool,
    from: Source,
}

fn from(source: Source) -> Value {
    text(source.name())
}

fn account(named: &Named, read: Option<(&Limits, &Spent)>) -> Value {
    let mut fields = vec![
        ("id", text(named.info.id)),
        ("label", text(named.info.label)),
        ("keyed", Value::Bool(named.info.access == Access::Key)),
        ("connected", Value::Bool(named.connected)),
    ];
    if !named.connected {
        return object(fields);
    }
    fields.push(("from", from(named.from)));
    let Some((read, spent)) = read else {
        fields.push(("reading", Value::Bool(true)));
        return object(fields);
    };
    fields.extend([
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

fn tools(config: Option<&Value>, source: &dyn Fn(&str, &str) -> Source, grants: &Grants) -> Value {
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
            ("approved", Value::Bool(grants.fits(each, None).is_ok())),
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

fn servers(preset: &Preset) -> Value {
    let all = preset.servers();
    Value::Array(all.into_iter().map(text).collect())
}

fn catalog(catalog: &Catalog) -> Value {
    let each = catalog.presets.iter().map(|preset| {
        object(vec![
            ("name", text(&preset.name)),
            ("label", text(&preset.label)),
            ("mark", text(&preset.mark)),
            ("servers", servers(preset)),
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

fn together<T>(
    ids: &[Option<&str>],
    limits: &(dyn Fn(&str) -> Limits + Sync),
    beside: impl FnOnce() -> T,
) -> (Vec<Limits>, T) {
    thread::scope(|scope| {
        let started: Vec<_> = ids
            .iter()
            .map(|id| id.map(|id| scope.spawn(move || limits(id))))
            .collect();
        let done = beside();
        let read = started.into_iter().map(|handle| match handle {
            Some(handle) => handle.join().unwrap_or_else(|_| Err(STOPPED.to_string())),
            None => Ok(Plan::default()),
        });
        (read.collect(), done)
    })
}

fn read(
    parts: Parts,
    host: &Host,
    (signins, listed): (&Signins, &[Listed]),
    language: &str,
) -> Result<Vec<(Limits, Spent)>, String> {
    let session = Session::open(parts, &host.core)?;
    let kept = builtin::store::kept(host.lent.files, &host.home);
    let asks = |each: &Listed| {
        let provider = signins.provider(each.info.id);
        let silent = provider.is_ok_and(|each| each.plan_limits().is_none());
        (each.connected && !silent).then_some(each.info.id)
    };
    let ids: Vec<Option<&str>> = listed.iter().map(asks).collect();
    let limits = |id: &str| session.plan_limits_of(id, language);
    let since = host.clock.now_ms() - DAYS * DAY;
    let (plans, calls) = together(&ids, &limits, || calls(&kept, since));
    let each = listed.iter().zip(plans);
    Ok(each
        .map(|(each, plan)| (plan, spent(&calls, each.info.id)))
        .collect())
}

pub fn run(loaded: Loaded, wanted: &Wanted) -> Result<(), String> {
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
        let listed = signins.listed();
        let read = match wanted.listed {
            true => None,
            false => Some(read(parts, host, (&signins, &listed), &wanted.language)?),
        };
        let person = crate::app::machine::personal();
        let grants = crate::app::machine::grants();
        let store = person.map(|person| person.store(host.lent.files, &host.home));
        let source = |kind: &str, name: &str| {
            let found = store.as_ref().map(|store| store.source(kind, name));
            found.and_then(Result::ok).unwrap_or(Source::Server)
        };
        let each = listed.iter().enumerate().map(|(at, each)| {
            let named = Named {
                info: &each.info,
                connected: each.connected,
                from: source("providers", each.info.id),
            };
            let read = read.as_ref().and_then(|read| read.get(at));
            account(&named, read.map(|(plan, spent)| (plan, spent)))
        });
        let accounts = Value::Array(each.collect());
        let all = object(vec![
            (ACCOUNTS, accounts),
            ("tools", tools(host.config.as_ref(), &source, &grants)),
            ("catalog", catalog(&loaded.catalog)),
        ]);
        writeln!(std::io::stdout(), "{}", all.to_json()).map_err(|error| error.to_string())
    })
}

#[cfg(test)]
mod tests;
