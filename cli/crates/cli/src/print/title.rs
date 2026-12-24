use super::front::text;
use super::turn::{pinned, summary};
use super::{Asked, Format, args, hosted, printer, warn};
use crate::app::plugins::Loaded;
use crate::app::startup::veil;
use builtin::agents::choices::Choices;
use builtin::hooks::language::{DEFAULT_LANGUAGE, LANGUAGE_KEY};
use builtin::signin::Signins;
use commands::side::{self, Classes};
use harness::{Parts, Session};
use json::Value;
use std::io::{Read, Write};

const TITLE: &str = "title";
const PRIORITY: &str = "priority";
const TYPE: &str = "taskType";
const KIND: &str = "kind";

pub fn asked(given: &[String]) -> Result<Option<Asked>, String> {
    let Some((verb @ (TITLE | PRIORITY | KIND), rest)) = given
        .split_first()
        .map(|(verb, rest)| (verb.as_str(), rest))
    else {
        return Ok(None);
    };
    let printed = ["-p", verb].map(str::to_string);
    let asked = args::asked(&[&printed[..], rest].concat())?;
    Ok(asked.map(|asked| Asked {
        format: Format::Jsonl,
        ..asked
    }))
}

fn language(asked: &Asked) -> &str {
    let mut given = asked.settings.iter();
    let found = given.find(|(key, _)| key == LANGUAGE_KEY);
    let found = found.and_then(|(_, value)| value.as_str());
    found.filter(|name| *name != DEFAULT_LANGUAGE).unwrap_or("")
}

fn classified(classes: Classes) -> Vec<(&'static str, String)> {
    vec![(PRIORITY, classes.priority), (TYPE, classes.sort)]
}

fn or_empty<T: Default>(answer: Result<T, String>) -> T {
    answer.unwrap_or_else(|why| {
        warn(&[why]);
        T::default()
    })
}

pub fn run(loaded: Loaded, asked: &Asked) -> Result<(), String> {
    let mut request = String::new();
    std::io::stdin()
        .read_to_string(&mut request)
        .map_err(|error| format!("cannot read what to name: {error}"))?;
    let printer = printer(asked);
    hosted(loaded, asked, &printer, |loaded, host, (prepared, _)| {
        let signins = Signins::load(host.config.as_ref(), host.lent.vault, host.env)?;
        let brought = &loaded.brought;
        let choices = Choices::new(brought.tiers.clone()).with_roles(&brought.roles);
        let hidden = veil(host, &prepared.config).map(builtin::veil::hooks);
        let person = crate::app::machine::personal();
        let mut hooks = builtin::store::usage(&host.home, person.as_ref());
        hooks.extend(hidden.unwrap_or_default());
        let parts = Parts {
            providers: signins.instances(loaded.providers)?,
            agents: builtin::agents::all(),
            tools: Vec::new(),
            skills: Vec::new(),
            models: Some(Box::new(choices)),
            agent_options: Vec::new(),
            agent_about: None,
            hooks,
        };
        let mut session = Session::open(parts, &host.core)?;
        pinned(&mut session, &signins, asked)?;
        let given = side::Asked::read(&request);
        let verb = asked.prompt.as_str();
        let answer = match verb {
            PRIORITY => classified(or_empty(side::ranked(&mut session, &given))),
            KIND => vec![(KIND, or_empty(side::sorted(&mut session, &given)))],
            _ => {
                let title = side::named(&mut session, &given, language(asked));
                vec![(TITLE, or_empty(title))]
            }
        };
        let title = answer.iter().find(|(name, _)| *name == TITLE);
        let title = title.map_or("", |(_, title)| title);
        let mut told = summary(&session, title, 0, Vec::new());
        if let Value::Object(fields) = &mut told {
            let named = answer.iter().filter(|(name, _)| *name != TITLE);
            fields.extend(named.map(|(name, answer)| (name.to_string(), text(answer))));
        }
        writeln!(std::io::stdout(), "{}", told.to_json()).map_err(|error| error.to_string())
    })
}

#[cfg(test)]
mod tests;
