use super::relayed::Relayed;
use builtin::background::{Asker, DETACHED_REPORT, Feed, Relay, Task, task_path};
use builtin::mail::{Letter, Mail};
use commands::App;
use harness::Assignment;
use std::sync::atomic::AtomicUsize;

pub fn task(app: &App, name: &str) -> Result<Task, String> {
    let files = app.host.lent.files;
    let path = task_path(&app.host.home, name)?;
    let value = json::parse(&files.read(&path)?)
        .map_err(|problem| format!("the task file is not JSON: {problem}"))?;
    Task::read(&value)
}

fn assignment(task: Task, told: String) -> Assignment {
    let prompt = match told.is_empty() {
        true => task.prompt,
        false => format!("{}\n\n{told}", task.prompt),
    };
    Assignment {
        thread: task.id,
        agent: task.agent,
        label: task.label,
        prompt,
        history: task.history,
        root: task.root,
        model: task.model,
        effort: task.effort,
    }
}

fn carried(app: &App, task: &mut Task) {
    if let json::Value::Object(_) = task.metadata {
        let metadata = std::mem::replace(&mut task.metadata, json::Value::Null);
        let named = metadata.get("task").and_then(json::Value::as_str);
        app.session.set_task(named);
        app.session.set_metadata(metadata);
    }
}

fn widened(app: &mut App, folders: Vec<String>, told: impl FnOnce(&[String]) -> String) -> String {
    let inherited: Vec<String> = folders
        .into_iter()
        .filter(|folder| app.session.add_folder(folder))
        .collect();
    match inherited.is_empty() {
        true => String::new(),
        false => told(&inherited),
    }
}

pub fn run(
    app: &mut App,
    (name, mut task): (&str, Task),
    folders: Vec<String>,
    told: impl FnOnce(&[String]) -> String,
) -> Result<(), String> {
    let host = app.host;
    let _ = host.lent.files.remove(&task_path(&host.home, name)?);
    let told = widened(app, folders, told);
    carried(app, &mut task);
    let (parent, id, label, quiet) = (
        task.parent.clone(),
        task.id.clone(),
        task.label.clone(),
        task.quiet,
    );
    let mail = Mail {
        files: host.lent.files,
        home: &host.home,
    };
    let front = Relayed {
        outer: host.front,
        relay: Relay {
            files: host.lent.files,
            home: &host.home,
        },
        mail: Mail {
            files: host.lent.files,
            home: &host.home,
        },
        feed: Feed {
            files: host.lent.files,
            home: &host.home,
        },
        clock: host.clock,
        random: host.random,
        parent: &parent,
        task: name,
        asker: Asker {
            id: &id,
            label: &label,
        },
        asked: AtomicUsize::new(0),
    };
    let done = app.session.assign(&front, assignment(task, told));
    if quiet {
        return Ok(());
    }
    let report = done.unwrap_or_else(|problem| format!("It failed: {problem}"));
    let letter = Letter {
        from: app.session.id().to_string(),
        text: format!("{DETACHED_REPORT}\n\n[{id}: {label}]\n\n{report}"),
        outside: false,
    };
    let name = format!("{id}-{}", host.clock.now_ms());
    mail.send(&letter, &parent, &name).map(|_| ())
}
