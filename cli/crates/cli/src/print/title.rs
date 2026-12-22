use super::front::text;
use super::turn::{pinned, summary};
use super::{Asked, Format, args, hosted, printer, warn};
use crate::app::plugins::Loaded;
use crate::app::startup::veil;
use builtin::agents::choices::Choices;
use builtin::hooks::language::{DEFAULT_LANGUAGE, LANGUAGE_KEY};
use builtin::signin::Signins;
use commands::side::Named;
use harness::{Parts, Session};
use json::Value;
use std::io::{Read, Write};

const TITLE: &str = "title";

pub fn asked(given: &[String]) -> Result<Option<Asked>, String> {
    let Some((TITLE, rest)) = given
        .split_first()
        .map(|(verb, rest)| (verb.as_str(), rest))
    else {
        return Ok(None);
    };
    let printed = ["-p", TITLE].map(str::to_string);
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
        let parts = Parts {
            providers: signins.instances(loaded.providers)?,
            agents: builtin::agents::all(),
            tools: Vec::new(),
            skills: Vec::new(),
            models: Some(Box::new(choices)),
            agent_options: Vec::new(),
            agent_about: None,
            hooks: hidden.unwrap_or_default(),
        };
        let mut session = Session::open(parts, &host.core)?;
        pinned(&mut session, &signins, asked)?;
        let named = commands::side::named(&mut session, &request, language(asked));
        let named = named.unwrap_or_else(|why| {
            warn(&[why]);
            Named::default()
        });
        let mut told = summary(&session, &named.title, 0, Vec::new());
        if let Value::Object(fields) = &mut told {
            fields.push(("priority".to_string(), text(&named.priority)));
        }
        writeln!(std::io::stdout(), "{}", told.to_json()).map_err(|error| error.to_string())
    })
}

#[cfg(test)]
mod tests;
