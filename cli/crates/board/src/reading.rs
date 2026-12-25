use crate::jobs;
use crate::machine::spawned;
use crate::runner::Runner;
use crate::serving;
use crate::value::{said, string, text};
use json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

const TERMINATED: i32 = 15;
const LONGEST: usize = 2_000;

pub struct Started {
    pub child: Child,
    pub input: Sender<String>,
}

fn written(mut stdin: impl Write, lines: &Receiver<String>) {
    for line in lines {
        let sent = stdin.write_all(line.as_bytes());
        if sent.and_then(|()| stdin.flush()).is_err() {
            return;
        }
    }
}

pub fn started(mut command: Command) -> Result<Started, String> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = spawned(&mut command);
    let mut child = child.map_err(|error| format!("cannot start the agent: {error}"))?;
    let (input, lines) = channel();
    if let Some(stdin) = child.stdin.take() {
        thread::spawn(move || written(stdin, &lines));
    }
    Ok(Started { child, input })
}

fn last_words(err: &str, status: Option<ExitStatus>) -> String {
    let err = err.trim();
    if !err.is_empty() {
        let skipped = err.chars().count().saturating_sub(LONGEST);
        return err.chars().skip(skipped).collect();
    }
    let code = status.and_then(|status| status.code());
    let signal = status.and_then(|status| status.signal());
    if signal == Some(TERMINATED) || code == Some(128 + TERMINATED) {
        return "stopped".to_string();
    }
    match code {
        Some(code) => format!("the agent ended with status {code}"),
        None => "the agent was killed".to_string(),
    }
}

pub fn read(runner: &Runner, live: (&str, u64), started: Started) {
    let last = followed(started, |event| heard(runner, live, event));
    runner.gone(live, &last);
}

pub fn followed(started: Started, mut heard: impl FnMut(&Value)) -> String {
    let Started { mut child, input } = started;
    drop(input);
    let errors = child.stderr.take().map(|mut stderr| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stderr.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    });
    if let Some(stdout) = child.stdout.take() {
        let mut lines = BufReader::new(stdout);
        let mut line = Vec::new();
        while lines
            .read_until(b'\n', &mut line)
            .is_ok_and(|read| read > 0)
        {
            if let Ok(event) = json::parse(&String::from_utf8_lossy(&line)) {
                heard(&event);
            }
            line.clear();
        }
    }
    let status = child.wait().ok();
    let err = errors.and_then(|errors| errors.join().ok());
    last_words(&err.unwrap_or_default(), status)
}

fn mode(named: &str) -> Option<&'static str> {
    match named.to_lowercase().as_str() {
        "default" | "ask" => Some("default"),
        "accept_edits" | "accept edits" => Some("accept_edits"),
        "plan" => Some("plan"),
        "bypass" => Some("bypass"),
        _ => None,
    }
}

fn aside(runner: &Runner, (id, number): (&str, u64), event: &Value) -> bool {
    match text(event, "type") {
        "menu" => {
            runner.with_live((id, number), |live| live.console = true);
            runner.offered(event);
        }
        "mentions" => runner.offered(event),
        "model" => runner.chose((id, number), event),
        "session" => {
            let session = text(event, "session");
            runner.store.edit(id, |card| card.say("session", session));
            runner.store.later(id);
        }
        "busy" => {}
        kind @ ("board" | "prototype") => {
            let live = runner.with_live((id, number), |_| ()).is_some();
            match runner.heed().filter(|_| live) {
                Some(heed) if kind == "board" => heed.consulted(id, event),
                Some(heed) => heed.prototyped(id, event),
                None => {}
            }
        }
        "account" => {
            runner
                .store
                .changed((id, false), |card| serving::told(card, event));
        }
        "carrying" => runner.carrying((id, number), event),
        "log" => runner.looks.found(event),
        "job" => {
            if runner.with_live((id, number), |_| ()).is_some() {
                runner
                    .store
                    .changed((id, false), |card| jobs::told(card, event));
            }
        }
        "reveal" => {
            let folder = text(event, "folder");
            let opener = match cfg!(target_os = "macos") {
                true => "open",
                false => "xdg-open",
            };
            if folder.starts_with('/') {
                runner.programs.run(&[opener, folder], "/".as_ref());
            }
        }
        "moved" => {
            let Some(mode) = mode(&said(event.get("mode"))) else {
                return true;
            };
            let other = runner.store.edit(id, |card| !card.is("mode", mode));
            if other == Some(true) {
                let work = |card: &mut crate::card::Card| card.say("mode", mode);
                runner.store.changed((id, false), work);
            }
        }
        _ => return false,
    }
    true
}

fn heard(runner: &Runner, live: (&str, u64), event: &Value) {
    if aside(runner, live, event) {
        return;
    }
    let id = live.0;
    if !text(event, "thread").is_empty() {
        if runner.with_live(live, |_| ()).is_some() {
            let root = runner.store.get(id);
            let root = root.map_or_else(String::new, |card| card.text("worktree").to_string());
            runner.agents.heard(id, event, root.as_ref());
        }
        return;
    }
    match text(event, "type") {
        "permission" | "question" | "review" => {
            runner.sending.alone(id, || recorded(runner, live, event));
        }
        _ => recorded(runner, live, event),
    }
}

fn recorded(runner: &Runner, live: (&str, u64), event: &Value) {
    let id = live.0;
    let drawn = runner.heed().and_then(|heed| heed.drawn(id, event));
    let event = &runner.apart(live, drawn.as_ref().unwrap_or(event));
    let folded = runner.with_live(live, |live| {
        let told = runner.folded(id, &mut live.folded, event);
        told.then(|| (live.folded.asked.clone(), live.console))
    });
    let Some((asked, console)) = folded.flatten() else {
        return;
    };
    let waits = || {
        runner
            .store
            .change(id, |card| card.set("state", string("waiting")))
    };
    match text(event, "type") {
        "permission" | "question" | "review" => {
            if asked.is_some_and(|ask| !runner.asked(id, &ask)) {
                waits();
            } else {
                runner.store.put(id);
            }
        }
        "dialog" => {
            waits();
        }
        "done" => runner.ended(live, event.get("ok") != Some(&Value::Bool(false))),
        "result" if !console => runner.ended(live, true),
        "error" if !console => runner.ended(live, false),
        kind => {
            if kind == "dialog_closed" {
                runner.resumed(id);
            }
            runner.store.later(id);
        }
    }
}
