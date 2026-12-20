use crate::app::App;
use crate::views::panel;
use builtin::workflows::{Ledger, Record, checked, fresh_run};
use json::Value;
use words::tr;

const LISTED: usize = 15;

pub fn runs(app: &App) -> Vec<Record> {
    let ledger = Ledger {
        files: app.host.lent.files,
        home: &app.host.home,
    };
    let mut records = ledger.records();
    records.truncate(LISTED);
    records
}

fn started(app: &App, words: &[&str]) -> Result<String, String> {
    let shell = app.host.lent.shell;
    app.desk.runner.start(shell, &app.host.root, words)
}

pub fn start(app: &App, name: &str, args: &str) -> Result<(), String> {
    let run = fresh_run(name, app.host.clock.now_ms(), &app.host.random.token(6));
    let input = Value::Object(vec![("args".to_string(), Value::String(args.to_string()))]);
    let input = input.to_json();
    started(app, &["run", name, "--run", &run, "--input", &input])?;
    app.console
        .note("workflow start", &[("workflow", name), ("run", &run)]);
    app.console.brief(&tr!(
        "started {0} in the background; /workflows {0} shows how it goes",
        run
    ))
}

fn listed(app: &App) -> Result<(), String> {
    let found = &app.workflows;
    let width = found.workflows.iter().map(|each| each.name.len()).max();
    let width = width.unwrap_or(0);
    let mut lines: Vec<String> = found
        .workflows
        .iter()
        .map(|each| format!("/{:<width$}  {}", each.name, each.description))
        .collect();
    if lines.is_empty() {
        lines.push(tr!(
            "no workflow yet: write one in {}/workflows/<name>/",
            toolbox::brand::folder()
        ));
    }
    lines.extend(
        found
            .problems
            .iter()
            .map(|problem| words::translate(problem)),
    );
    let runs = runs(app);
    if !runs.is_empty() {
        lines.push(String::new());
        lines.extend(runs.iter().map(Record::said));
    }
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    panel::show(app, tr!("Workflows"), &lines)
}

fn shown(app: &App, run: &str) -> Result<(), String> {
    checked(run)?;
    let ledger = Ledger {
        files: app.host.lent.files,
        home: &app.host.home,
    };
    let record = ledger.record(run)?;
    let log = ledger.log(run);
    let mut lines = vec![record.said(), String::new()];
    lines.extend(log.lines().map(str::to_string));
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    panel::show(app, run, &lines)
}

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        [] => listed(app),
        ["signal", run, name, payload @ ..] => {
            checked(run)?;
            let payload = payload.join(" ");
            let payload = match payload.is_empty() {
                true => "null".to_string(),
                false => payload,
            };
            started(app, &["signal", run, name, "--payload", &payload])?;
            app.console.brief(&tr!("sent {} to {}", name, run))
        }
        ["cancel", run] => {
            checked(run)?;
            started(app, &["cancel", run])?;
            app.console.brief(&tr!("cancelling {}", run))
        }
        [run] => shown(app, run),
        _ => Err(tr!(
            "use /workflows, /workflows <run>, /workflows signal <run> <name> [<json>] or /workflows cancel <run>"
        )
        .to_string()),
    }
}
