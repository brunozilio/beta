use super::create::{basics, saved, step};
use crate::app::App;
use crate::console::{Filled, Step};
use builtin::tools::connector::{EventType, Kind, Service, Wire, event_types};
use builtin::watches::{Listen, Trigger, Watch};
use sys::tr;

pub fn servers(app: &App) -> Vec<Service> {
    let held = app.services.held();
    let mcp = held.iter().filter(|each| each.kind == Kind::Mcp);
    mcp.cloned().collect()
}

fn offered(app: &App, service: &Service) -> Result<Vec<EventType>, String> {
    let host = app.host;
    let wire = Wire {
        http: host.http,
        clock: host.clock,
        random: host.random,
        signers: app.services.signers(),
    };
    let mut found = Ok(Vec::new());
    let title = tr!("Events of {}", service.name);
    app.console
        .loading(&title, tr!("Asking which events it sends"), &mut || {
            found = event_types(&wire, host.vault, service);
        })?;
    let listened = found?
        .into_iter()
        .filter(|each| each.polled() || each.pushed());
    let listened: Vec<EventType> = listened.collect();
    match listened.is_empty() {
        true => Err(tr!(
            "{} sends no event this program can listen for; webhooks need an address the internet reaches",
            service.name
        )),
        false => Ok(listened),
    }
}

fn fields(event: &EventType) -> Vec<String> {
    let properties = event
        .input
        .get("properties")
        .and_then(json::Value::as_object);
    let names = properties
        .unwrap_or_default()
        .iter()
        .map(|(name, _)| name.clone());
    names.collect()
}

fn arguments(text: &str) -> Result<String, String> {
    let given = match text.trim() {
        "" => "{}",
        given => given,
    };
    let parsed = json::parse(given)
        .ok()
        .filter(|value| value.as_object().is_some());
    parsed
        .map(|value| value.to_json())
        .ok_or_else(|| tr!("give the arguments as a JSON object").to_string())
}

fn steps(event: &EventType) -> Vec<Step> {
    let fields = fields(event);
    let mut steps = vec![
        step(
            tr!("Name"),
            tr!("A short name: lowercase letters, digits and dashes"),
        ),
        step(tr!("Every"), tr!("How many minutes between checks")),
        step(
            tr!("Prompt"),
            tr!("What each run does, as you would ask it"),
        ),
    ];
    if !fields.is_empty() {
        steps.push(step(
            tr!("Arguments"),
            &tr!(
                "Arguments of {} as a JSON object; its fields: {}",
                event.name,
                fields.join(", ")
            ),
        ));
    }
    steps
}

pub fn on_an_event(app: &mut App) -> Result<String, String> {
    let servers = servers(app);
    let names: Vec<&str> = servers.iter().map(|each| each.name.as_str()).collect();
    let Some(at) = app
        .console
        .pick(tr!("Which MCP server sends the event?"), &names)?
    else {
        return Ok(String::new());
    };
    let service = &servers[at];
    let events = offered(app, service)?;
    let labels: Vec<&str> = events.iter().map(|each| each.name.as_str()).collect();
    let Some(picked) = app
        .console
        .pick(tr!("Which event starts a run?"), &labels)?
    else {
        return Ok(String::new());
    };
    let event = &events[picked];
    let steps = steps(event);
    let Filled::Done(mut answers) = app.console.form(&steps, tr!("Create"), true)? else {
        return Ok(String::new());
    };
    answers.resize(4, String::new());
    let [name, every, prompt, given] = answers.as_slice() else {
        return Ok(String::new());
    };
    let (name, every, prompt) = basics(app, name, every, prompt)?;
    let watch = Watch {
        name,
        folder: app.host.root.clone(),
        prompt,
        every,
        paused: false,
        trigger: Trigger::Event(Listen {
            service: service.name.clone(),
            event: event.name.clone(),
            arguments: arguments(given)?,
            push: !event.polled(),
        }),
    };
    saved(app, &watch)
}

#[cfg(test)]
mod tests {
    use super::arguments;

    #[test]
    fn arguments_are_a_json_object_and_empty_means_none() {
        assert_eq!(arguments("").unwrap(), "{}");
        assert_eq!(
            arguments(r#" {"severity":"P1"} "#).unwrap(),
            r#"{"severity":"P1"}"#
        );
        assert!(arguments("[1]").is_err() && arguments("severity").is_err());
    }
}
