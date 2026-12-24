mod acting;
mod desktop;
mod serving;

pub use serving::serve;

use browser::relayed::Elsewhere;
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
const STOPPED: &str = "the screen on the server stopped answering; call again to open a new one";

pub fn asked(args: &[String]) -> bool {
    matches!(args, [word] if word == station::WORD)
}

struct Line<W> {
    input: W,
    answers: Receiver<String>,
    asked: u64,
}

struct Running {
    line: Line<ChildStdin>,
    station: Station,
}

type Visiting = Box<dyn Fn() -> bool + Send + Sync>;

pub struct Served {
    sandbox: Sandbox,
    visiting: Visiting,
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
            asked: 0,
        },
        station,
    })
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let fields = fields.into_iter();
    Value::Object(fields.map(|(name, v)| (name.to_string(), v)).collect())
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

enum Stop {
    Cancelled,
    Broken,
}

fn broken(cause: &str) -> String {
    match cause.is_empty() {
        true => STOPPED.to_string(),
        false => format!("{STOPPED} (it said: {cause})"),
    }
}

impl<W: Write> Line<W> {
    fn answer(&self, line: &str) -> Result<Option<Value>, Stop> {
        let told = json::parse(line).map_err(|_| Stop::Broken)?;
        let own = told.get("id").and_then(Value::as_f64) == Some(self.asked as f64);
        Ok(told.get("answer").filter(|_| own).cloned())
    }

    fn exchange(
        &mut self,
        (name, input): (&str, &Value),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Value, Stop> {
        self.asked += 1;
        let sent = object(vec![
            ("id", Value::Number(self.asked as f64)),
            ("name", text(name)),
            ("input", input.clone()),
        ]);
        writeln!(self.input, "{}", sent.to_json())
            .and_then(|()| self.input.flush())
            .map_err(|_| Stop::Broken)?;
        let since = Instant::now();
        loop {
            match self.answers.recv_timeout(LOOK) {
                Ok(line) => {
                    if let Some(answer) = self.answer(&line)? {
                        return Ok(answer);
                    }
                }
                Err(RecvTimeoutError::Timeout) if cancelled() => return Err(Stop::Cancelled),
                Err(RecvTimeoutError::Timeout) if since.elapsed() < WAIT => {}
                Err(_) => return Err(Stop::Broken),
            }
        }
    }
}

impl Elsewhere for Served {
    fn instead(&self) -> bool {
        (self.visiting)()
    }

    fn apart(&self) -> Option<String> {
        self.sandbox.elsewhere()
    }

    fn call(
        &self,
        name: &str,
        input: &Value,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Value, String> {
        let mut held = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = held.take();
        let kept = kept.and_then(|mut each| each.station.serves(&self.sandbox).then_some(each));
        let mut running = match kept {
            Some(running) => running,
            None => started(&self.sandbox, cancelled)?,
        };
        let answer = running.line.exchange((name, input), cancelled);
        let cause = match answer {
            Err(Stop::Broken) => running.station.cause(),
            _ => {
                *held = Some(running);
                String::new()
            }
        };
        answer.map_err(|stop| match stop {
            Stop::Cancelled => "cancelled".to_string(),
            Stop::Broken => broken(&cause),
        })
    }
}

pub fn offer(sandbox: Option<&Sandbox>, visiting: Visiting) -> Option<Box<dyn sdk::Tool>> {
    let sandbox = sandbox.filter(|_| cfg!(target_os = "linux"))?;
    let served = Arc::new(Served {
        sandbox: sandbox.clone(),
        visiting,
        running: Mutex::new(None),
    });
    browser::relayed::fall_back(served.clone());
    Some(Box::new(desktop::Desktop(served)))
}

#[cfg(test)]
mod tests;
