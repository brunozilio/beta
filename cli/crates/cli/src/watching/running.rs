use builtin::watches::{self, Run, Shelf, Watch};
use json::Value;
use sdk::ports::{Clock, Files};
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use words::tr;

const LONGEST: usize = 600;
const LEFT: &str = "the server stopped before this run ended";
const SILENT: &str = "the run ended without an answer";

static RUNNING: AtomicUsize = AtomicUsize::new(0);

pub fn running() -> usize {
    RUNNING.load(Ordering::SeqCst)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Said {
    pub session: String,
    pub error: String,
    answered: bool,
}

impl Said {
    fn hear(&mut self, line: &str) {
        let Ok(event) = json::parse(line.trim()) else {
            return;
        };
        let text = |name: &str| event.get(name).and_then(Value::as_str).unwrap_or("");
        match text("type") {
            "result" => {
                self.session = text("session").to_string();
                self.answered = true;
            }
            "error" => self.error = text("text").to_string(),
            _ => {}
        }
    }

    pub fn read(output: impl Read) -> Said {
        let mut said = Said::default();
        let lines = BufReader::new(output).lines().map_while(Result::ok);
        lines.for_each(|line| said.hear(&line));
        said
    }

    pub fn ended(self, told: &str) -> Said {
        if self.answered || !self.error.is_empty() {
            return self;
        }
        let last = told.lines().rfind(|line| !line.trim().is_empty());
        let error = last.unwrap_or(SILENT).trim();
        let error = error.strip_prefix(&tr!("error: {}", "")).unwrap_or(error);
        Said {
            error: error.chars().take(LONGEST).collect(),
            ..self
        }
    }
}

fn command(home: &str, (watch, run): (&Watch, &Run)) -> Result<Command, String> {
    let program = std::env::current_exe()
        .map_err(|error| format!("cannot find the running program: {error}"))?;
    let mut command = Command::new(program);
    command
        .args(["-p", &watches::message(watch, run)])
        .args(["--output-format", "jsonl"])
        .args(["--by", &super::by(&watch.name).value().to_json()])
        .current_dir(&watch.folder)
        .env_remove(remote::process::within())
        .env(remote::process::home_variable(), home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(command)
}

fn finished(mut child: Child) -> Said {
    let errors = child.stderr.take();
    let told = thread::spawn(move || {
        let mut told = String::new();
        if let Some(mut errors) = errors {
            let _ = errors.read_to_string(&mut told);
        }
        told
    });
    let said = child.stdout.take().map(Said::read).unwrap_or_default();
    let _ = child.wait();
    said.ended(&told.join().unwrap_or_default())
}

pub(super) fn kept(files: &dyn Files, home: &str, place: (&str, &str), (said, now): (Said, i64)) {
    let shelf = Shelf { files, home };
    let Ok(run) = shelf.run(place.0, place.1) else {
        return;
    };
    let ended = Run {
        session: said.session,
        error: said.error,
        ended_ms: now,
        ..run
    };
    let _ = shelf.keep_run(place.0, &ended);
}

pub(super) fn launcher(home: &str) -> impl Fn(&Watch, &Run) -> Result<(), String> + use<> {
    let home = home.to_string();
    move |watch: &Watch, run: &Run| {
        let child = command(&home, (watch, run))?
            .spawn()
            .map_err(|error| format!("cannot start a run in {}: {error}", watch.folder))?;
        RUNNING.fetch_add(1, Ordering::SeqCst);
        let (home, name, id) = (home.clone(), watch.name.clone(), run.id.clone());
        thread::spawn(move || {
            let said = finished(child);
            let now = local::clock::Clock.now_ms();
            kept(&local::files::Files, &home, (&name, &id), (said, now));
            RUNNING.fetch_sub(1, Ordering::SeqCst);
        });
        Ok(())
    }
}

pub(super) fn settled(files: &dyn Files, home: &str, now: i64) {
    let shelf = Shelf { files, home };
    for watch in shelf.all().0 {
        let left = shelf.runs(&watch.name).into_iter();
        for run in left.filter(|run| run.ended_ms == 0 && run.error.is_empty()) {
            let said = Said {
                session: run.session,
                error: LEFT.to_string(),
                ..Said::default()
            };
            kept(files, home, (&watch.name, &run.id), (said, now));
        }
    }
}

#[cfg(test)]
mod tests;
