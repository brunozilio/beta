mod serving;

pub use serving::serve;

use crate::app::desktop;
use crate::app::machine::{browser_home, personal};
use crate::app::phone::{self, Started};
use browser::relayed::Elsewhere;
use builtin::store::Personal;
use json::Value;
use local::sandbox::Sandbox;
use local::station::{self, Station};
use std::io::{BufRead, BufReader, Write};
use std::process::ChildStdin;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(100);
const WAIT: Duration = Duration::from_secs(200);
const CANCELLED: &str = "cancelled";
const STOPPED: &str = "the browser on the server stopped answering; call again to start a new one";

struct Line {
    input: ChildStdin,
    answers: Receiver<String>,
    late: usize,
}

struct Running {
    line: Line,
    station: Station,
}

fn explained(problem: String, cause: &str) -> String {
    match cause.is_empty() {
        true => problem,
        false => format!("{problem} (it said: {cause})"),
    }
}

pub struct Served {
    sandbox: Option<Sandbox>,
    running: Mutex<Option<Running>>,
}

fn started(sandbox: &Sandbox, cancelled: &dyn Fn() -> bool) -> Result<Running, String> {
    let mut station = station::start(sandbox, cancelled)?;
    let (Some(input), Some(output)) = (station.child.stdin.take(), station.child.stdout.take())
    else {
        return Err(STOPPED.to_string());
    };
    let (told, answers) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if told.send(line).is_err() {
                return;
            }
        }
    });
    Ok(Running {
        line: Line {
            input,
            answers,
            late: 0,
        },
        station,
    })
}

fn request(name: &str, input: &Value) -> String {
    Value::Object(vec![
        ("name".to_string(), Value::String(name.to_string())),
        ("input".to_string(), input.clone()),
    ])
    .to_json()
}

fn exchanged(line: &mut Line, sent: &str, cancelled: &dyn Fn() -> bool) -> Result<Value, String> {
    writeln!(line.input, "{sent}")
        .and_then(|()| line.input.flush())
        .map_err(|_| STOPPED.to_string())?;
    let asked = Instant::now();
    loop {
        match line.answers.recv_timeout(LOOK) {
            Ok(_) if line.late > 0 => line.late -= 1,
            Ok(answer) => return json::parse(&answer).map_err(|_| STOPPED.to_string()),
            Err(RecvTimeoutError::Timeout) if cancelled() => {
                line.late += 1;
                return Err(CANCELLED.to_string());
            }
            Err(RecvTimeoutError::Timeout) if asked.elapsed() < WAIT => {}
            Err(_) => return Err(STOPPED.to_string()),
        }
    }
}

impl Elsewhere for Served {
    fn call(
        &self,
        name: &str,
        input: &Value,
        cancelled: &dyn Fn() -> bool,
    ) -> Option<Result<Value, String>> {
        let Some(sandbox) = &self.sandbox else {
            return Some(Err(
                "the browser on the server needs the sandbox, which is off here; turn the sandbox on, or connect a browser of your own with the extension".to_string(),
            ));
        };
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if running.is_none() {
            match started(sandbox, cancelled) {
                Ok(made) => *running = Some(made),
                Err(problem) => return Some(Err(problem)),
            }
        }
        let line = &mut running.as_mut()?.line;
        match exchanged(line, &request(name, input), cancelled) {
            Ok(answer) => Some(Ok(answer)),
            Err(problem) if problem == CANCELLED => Some(Err(problem)),
            Err(problem) => {
                let cause = running.take().map(|mut ended| ended.station.cause());
                Some(Err(explained(problem, &cause.unwrap_or_default())))
            }
        }
    }
}

fn lent(person: Option<&Personal>, home: &str) -> Option<browser::Home> {
    browser_home(person, home).filter(browser::Home::is_lent)
}

fn unsandboxed(person: Option<&Personal>, sandbox: bool) -> bool {
    !sandbox && person.is_some_and(|person| !person.tools)
}

fn runs_the_server(person: Option<&Personal>, started: Started, screenless: bool) -> bool {
    person.is_none() && started == Started::Phone && screenless
}

pub fn offer(sandbox: Option<&Sandbox>, home: &str) {
    let person = personal();
    let lent = lent(person.as_ref(), home);
    let owner = runs_the_server(person.as_ref(), phone::started(), desktop::screenless());
    if lent.is_none() && !owner && !unsandboxed(person.as_ref(), sandbox.is_some()) {
        return;
    }
    if let Some(lent) = lent {
        browser::configure(lent);
    }
    browser::relayed::fall_back(Arc::new(Served {
        sandbox: sandbox.cloned(),
        running: Mutex::new(None),
    }));
}

#[cfg(test)]
mod tests;
