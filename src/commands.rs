use std::io::Write;

use ui::theme;

use crate::app::{Session, lock};
use crate::data::{self, COMMANDS, EFFORTS, MODELS, SESSIONS, Saved};
use crate::script::{SCENARIOS, Scenario};

const METER_CELLS: usize = 30;

pub fn handle<W: Write + Send>(session: &mut Session<W>, input: &str) -> Result<(), String> {
    if input.is_empty() {
        return Ok(());
    }
    let Some(command) = input.strip_prefix('/') else {
        return prompt(session, input);
    };
    let (name, args) = command.split_once(' ').unwrap_or((command, ""));
    let args = args.trim();
    match name {
        "help" => help(session),
        "clear" => clear(session),
        "context" => context(session),
        "status" => status(session),
        "model" => model(session, args),
        "effort" => effort(session, args),
        "demo" => demo(session, args),
        "resume" => resume(session, args),
        "btw" => session.notice("/btw answers on the side while a turn is running."),
        _ => Err(format!(
            "unknown command /{name}. Type /help to list the commands."
        )),
    }
}

fn prompt<W: Write + Send>(session: &mut Session<W>, input: &str) -> Result<(), String> {
    let scenario = match named(input) {
        Some(scenario) => scenario,
        None => {
            let scenario = &SCENARIOS[session.next % SCENARIOS.len()];
            session.next += 1;
            scenario
        }
    };
    session.turn(scenario.steps).map(|_| ())
}

fn named(input: &str) -> Option<&'static Scenario> {
    let lower = input.to_lowercase();
    SCENARIOS.iter().find(|scenario| {
        lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word == scenario.name)
    })
}

fn help<W: Write + Send>(session: &mut Session<W>) -> Result<(), String> {
    let width = COMMANDS
        .iter()
        .map(|(name, _)| name.len())
        .max()
        .unwrap_or(0);
    let lines: Vec<String> = COMMANDS
        .iter()
        .map(|(name, description)| format!("/{name:<width$}  {description}"))
        .collect();
    panel(session, "Commands", &lines)
}

fn status<W: Write + Send>(session: &mut Session<W>) -> Result<(), String> {
    let lines = vec![
        format!("session  {}", data::SESSION_ID),
        format!("model    {}", session.model),
        format!("effort   {}", session.effort),
        format!(
            "context  {} of {} tokens ({}%)",
            theme::format_tokens(session.used),
            theme::format_tokens(data::WINDOW),
            session.context_percent()
        ),
        "data     mock: no model is called and no file is written".to_string(),
    ];
    panel(session, "Status", &lines)
}

fn panel<W: Write + Send>(
    session: &mut Session<W>,
    title: &str,
    lines: &[String],
) -> Result<(), String> {
    if lock(&session.ui).panel(title, lines)? {
        return session.notice(&format!("{title} dialog dismissed"));
    }
    let theme = *lock(&session.ui).theme();
    session.notice(&format!("{}\n\n{}", theme.bold(title), lines.join("\n")))
}

fn context<W: Write + Send>(session: &mut Session<W>) -> Result<(), String> {
    let theme = *lock(&session.ui).theme();
    let meter = theme::meter(&theme, session.used, data::WINDOW, METER_CELLS);
    session.notice(&format!(
        "{meter} {}%\n{} of {} tokens",
        session.context_percent(),
        theme::format_tokens(session.used),
        theme::format_tokens(data::WINDOW)
    ))
}

fn clear<W: Write + Send>(session: &mut Session<W>) -> Result<(), String> {
    session.used = data::STARTING_CONTEXT;
    lock(&session.ui).set_tasks(Vec::new());
    lock(&session.ui).clear()?;
    session.welcome()
}

fn model<W: Write + Send>(session: &mut Session<W>, args: &str) -> Result<(), String> {
    let Some(picked) = choice(session, "Select a model", &MODELS, args, "model")? else {
        return Ok(());
    };
    session.model = picked.to_string();
    session.notice(&format!("Model set to {picked}"))
}

fn effort<W: Write + Send>(session: &mut Session<W>, args: &str) -> Result<(), String> {
    let Some(picked) = choice(session, "Select the effort", &EFFORTS, args, "effort")? else {
        return Ok(());
    };
    session.effort = picked.to_string();
    session.notice(&format!("Effort set to {picked}"))
}

fn choice<W: Write + Send>(
    session: &mut Session<W>,
    title: &str,
    known: &[&'static str],
    typed: &str,
    what: &str,
) -> Result<Option<&'static str>, String> {
    if typed.is_empty() {
        let picked = lock(&session.ui).choose(title, &[], known)?;
        return Ok(picked.and_then(|at| known.get(at).copied()));
    }
    match known.iter().find(|name| **name == typed) {
        Some(name) => Ok(Some(name)),
        None => Err(format!(
            "unknown {what} {typed}. Pick one of: {}.",
            known.join(", ")
        )),
    }
}

fn demo<W: Write + Send>(session: &mut Session<W>, args: &str) -> Result<(), String> {
    let scenario = match args.is_empty() {
        true => {
            let labels: Vec<String> = SCENARIOS
                .iter()
                .map(|scenario| format!("{} · {}", scenario.name, scenario.description))
                .collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let picked = lock(&session.ui).choose("Play a scenario", &[], &labels)?;
            match picked.and_then(|at| SCENARIOS.get(at)) {
                Some(scenario) => scenario,
                None => return Ok(()),
            }
        }
        false => SCENARIOS
            .iter()
            .find(|scenario| scenario.name == args)
            .ok_or_else(|| {
                let names: Vec<&str> = SCENARIOS.iter().map(|scenario| scenario.name).collect();
                format!(
                    "unknown scenario {args}. Pick one of: {}.",
                    names.join(", ")
                )
            })?,
    };
    session.turn(scenario.steps).map(|_| ())
}

fn resume<W: Write + Send>(session: &mut Session<W>, args: &str) -> Result<(), String> {
    let saved = match args.is_empty() {
        true => {
            let labels: Vec<String> = SESSIONS
                .iter()
                .map(|saved| format!("{} · {}", saved.id, saved.title))
                .collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let previews = SESSIONS.iter().map(preview).collect();
            let picked = lock(&session.ui).pick("Resume a session", &labels, previews)?;
            match picked.and_then(|at| SESSIONS.get(at)) {
                Some(saved) => saved,
                None => return Ok(()),
            }
        }
        false => SESSIONS
            .iter()
            .find(|saved| saved.id == args)
            .ok_or_else(|| format!("no session {args}. Type /resume to pick one."))?,
    };
    clear(session)?;
    let mut term = lock(&session.ui);
    term.echo(saved.prompt)?;
    term.stream(saved.reply, false)?;
    term.end_stream()
}

fn preview(saved: &Saved) -> Vec<String> {
    let mut lines = vec![format!("> {}", saved.prompt), String::new()];
    lines.extend(saved.reply.lines().map(str::to_string));
    lines
}

#[cfg(test)]
mod tests {
    use super::{handle, named};
    use crate::data::STARTING_CONTEXT;
    use crate::sink;
    use ui::theme::strip;

    #[test]
    fn an_unknown_command_says_how_to_list_the_known_ones() {
        let (mut session, _) = sink::session();
        assert_eq!(
            handle(&mut session, "/nope"),
            Err("unknown command /nope. Type /help to list the commands.".to_string())
        );
    }

    #[test]
    fn model_takes_a_known_name_and_refuses_the_rest() {
        let (mut session, _) = sink::session();
        handle(&mut session, "/model chatgpt/gpt-6.2-astra").unwrap();
        assert_eq!(session.model, "chatgpt/gpt-6.2-astra");
        assert!(handle(&mut session, "/model gpt-1").is_err());
        assert_eq!(session.model, "chatgpt/gpt-6.2-astra");
    }

    #[test]
    fn a_prompt_naming_a_scenario_plays_it_and_others_take_turns() {
        assert_eq!(
            named("show me the agents please").map(|s| s.name),
            Some("agents")
        );
        assert!(named("hello there").is_none());
        let (mut session, sink) = sink::session();
        handle(&mut session, "hello").unwrap();
        handle(&mut session, "again").unwrap();
        assert_eq!(session.next, 2);
        assert!(strip(&sink.text()).contains("read_file(crates/net/src/retry.rs)"));
    }

    #[test]
    fn clear_empties_the_context_and_resume_replays_a_session() {
        let (mut session, sink) = sink::session();
        handle(&mut session, "/demo chat").unwrap();
        assert!(session.used > STARTING_CONTEXT);
        handle(&mut session, "/resume mock-9d04c7").unwrap();
        assert_eq!(session.used, STARTING_CONTEXT);
        assert!(strip(&sink.text()).contains("add a /health endpoint"));
        assert!(handle(&mut session, "/resume nope").is_err());
    }

    #[test]
    fn help_and_status_print_when_no_dialog_can_open() {
        let (mut session, sink) = sink::session();
        handle(&mut session, "/help").unwrap();
        handle(&mut session, "/status").unwrap();
        let shown = strip(&sink.text());
        assert!(shown.contains("/model    Pick the model"));
        assert!(shown.contains("session  mock-7f3a9c"));
    }
}
