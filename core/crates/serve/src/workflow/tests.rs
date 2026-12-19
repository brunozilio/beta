mod concurrent;
mod hooks;
mod parents;
mod refusals;
mod runs;
mod telemetry;
mod timeouts;

use crate::workflow::serve;
use crate::{Machine, Named};
use json::Value;
use sdk::workflow::fields::{object, string, unsigned};
use sdk::workflow::{Definition, Entry, Failure, Journal, StepCall};
use std::io::{BufRead, BufReader, PipeWriter, Write, pipe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use testkit::workflow::{MemoryJournal, ScriptedHttp, SeededRandom, TestClock};
use wire::workflow::codec::{Wire, put, take};

pub(crate) type Said = Result<Value, Value>;

pub(crate) struct Channel {
    writer: Mutex<PipeWriter>,
    lines: Mutex<Receiver<Value>>,
    next: AtomicU64,
    pub(crate) journal: MemoryJournal,
    pub(crate) clock: Arc<TestClock>,
    pub(crate) http: Arc<ScriptedHttp>,
    pub(crate) notified: Mutex<Vec<(String, Value)>>,
}

pub(crate) fn open() -> Channel {
    let (engine_reads, channel_writes) = pipe().unwrap();
    let (channel_reads, engine_writes) = pipe().unwrap();
    let clock = Arc::new(TestClock::default());
    let http = Arc::new(ScriptedHttp::new());
    let machine = Machine {
        http: http.clone(),
        clock: clock.clone(),
        random: Arc::new(SeededRandom::new(7)),
        platform: sdk::Platform {
            os: "test".to_string(),
            arch: "test".to_string(),
        },
        engine: Named {
            name: "demo".to_string(),
            version: "0.1.0".to_string(),
            build: "1".to_string(),
        },
        home: "/home/test/.demo".to_string(),
    };
    thread::spawn(move || serve(machine, Box::new(engine_reads), Box::new(engine_writes)));
    let (sink, lines) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(channel_reads).lines() {
            let Ok(line) = line else { return };
            if sink.send(json::parse(&line).unwrap()).is_err() {
                return;
            }
        }
    });
    Channel {
        writer: Mutex::new(channel_writes),
        lines: Mutex::new(lines),
        next: AtomicU64::new(0),
        journal: MemoryJournal::new(),
        clock,
        http,
        notified: Mutex::new(Vec::new()),
    }
}

pub(crate) fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

pub(crate) fn fault(message: &str) -> Value {
    object(vec![("message", string(message))])
}

pub(crate) fn text_of(said: &Value) -> String {
    let message = said.get("message").and_then(Value::as_str);
    message.unwrap_or_default().to_string()
}

impl Channel {
    pub(crate) fn send(&self, message: &Value) {
        let mut writer = self.writer.lock().unwrap();
        writer
            .write_all(format!("{}\n", message.to_json()).as_bytes())
            .unwrap();
    }

    pub(crate) fn read(&self) -> Value {
        let lines = self.lines.lock().unwrap();
        lines
            .recv_timeout(Duration::from_secs(10))
            .expect("the engine said nothing")
    }

    pub(crate) fn request(&self, method: &str, params: Value) -> u64 {
        self.within(method, params, None)
    }

    pub(crate) fn within(&self, method: &str, params: Value, within: Option<&Value>) -> u64 {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let mut fields = vec![
            ("id", unsigned(id)),
            ("method", string(method)),
            ("params", params),
        ];
        fields.extend(within.map(|within| ("within", within.clone())));
        self.send(&object(fields));
        id
    }

    pub(crate) fn reply(&self, id: &Value, said: Said) {
        let outcome = match said {
            Ok(result) => ("result", result),
            Err(error) => ("error", error),
        };
        self.send(&object(vec![("id", id.clone()), outcome]));
    }

    pub(crate) fn answer_of(message: &Value) -> Said {
        match message.get("error") {
            Some(error) => Err(error.clone()),
            None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
        }
    }

    pub(crate) fn call(
        &self,
        method: &str,
        params: Value,
        serve: &dyn Fn(&str, &Value) -> Said,
    ) -> Said {
        let id = self.request(method, params);
        self.until(id, serve)
    }

    pub(crate) fn until(&self, id: u64, serve: &dyn Fn(&str, &Value) -> Said) -> Said {
        loop {
            let message = self.read();
            let Some(method) = message.get("method").and_then(Value::as_str) else {
                if message.get("id") == Some(&unsigned(id)) {
                    return Channel::answer_of(&message);
                }
                continue;
            };
            let params = message.get("params").cloned().unwrap_or(Value::Null);
            match message.get("id") {
                Some(asked) => self.reply(asked, serve(method, &params)),
                None => self
                    .notified
                    .lock()
                    .unwrap()
                    .push((method.to_string(), params)),
            }
        }
    }

    pub(crate) fn told(&self, method: &str) -> Vec<Value> {
        let notified = self.notified.lock().unwrap();
        let named = notified.iter().filter(|(told, _)| told == method);
        named.map(|(_, params)| params.clone()).collect()
    }

    pub(crate) fn hello(&self, extra: &str) -> Said {
        let params = parsed(&format!("{{\"protocol\":1{extra}}}"));
        self.call("hello", params, &|_, _| Err(fault("nothing to serve")))
    }

    pub(crate) fn register(&self, definitions: Vec<Definition>) -> Said {
        let params = object(vec![("definitions", put(&definitions))]);
        self.call("workflow.register", params, &|_, _| {
            Err(fault("nothing to serve"))
        })
    }

    pub(crate) fn ready(&self, extra: &str, definitions: Vec<Definition>) {
        self.hello(extra).unwrap();
        self.register(definitions).unwrap();
    }

    pub(crate) fn journaled(&self, method: &str, params: &Value) -> Option<Said> {
        let run = params
            .get("run")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match method {
            "journal.read" => Some(Ok(put(&self.journal.read(run).unwrap()))),
            "journal.append" => {
                let expected = params.get("expected").and_then(Value::as_f64).unwrap() as u64;
                let entries: Vec<Entry> = take(params.get("entries").unwrap()).unwrap();
                Some(match self.journal.append(run, expected, &entries) {
                    Ok(()) => Ok(Value::Null),
                    Err(error) => Err(parsed(&format!(
                        "{{\"message\":{},\"data\":{{\"kind\":\"conflict\"}}}}",
                        string(&error).to_json()
                    ))),
                })
            }
            _ => None,
        }
    }

    pub(crate) fn steps(
        &self,
        method: &str,
        params: &Value,
        step: &dyn Fn(&StepCall) -> Result<Value, Failure>,
    ) -> Said {
        if let Some(said) = self.journaled(method, params) {
            return said;
        }
        match method {
            "step.run" => {
                let call = StepCall::take(params).unwrap();
                Ok(step(&call).put())
            }
            other => Err(fault(&format!("the test channel serves no {other}"))),
        }
    }

    pub(crate) fn start(
        &self,
        params: &str,
        step: &dyn Fn(&StepCall) -> Result<Value, Failure>,
    ) -> Said {
        let serve = |method: &str, params: &Value| self.steps(method, params, step);
        self.call("run.start", parsed(params), &serve)
    }

    pub(crate) fn run_call(
        &self,
        method: &str,
        params: &str,
        step: &dyn Fn(&StepCall) -> Result<Value, Failure>,
    ) -> Said {
        let serve = |method: &str, params: &Value| self.steps(method, params, step);
        self.call(method, parsed(params), &serve)
    }
}

pub(crate) fn status_of(said: &Said) -> String {
    let outcome = said.as_ref().ok().and_then(|result| result.get("outcome"));
    let status = outcome.and_then(|outcome| outcome.get("status"));
    status.and_then(Value::as_str).unwrap_or("none").to_string()
}

pub(crate) fn echo(call: &StepCall) -> Result<Value, Failure> {
    Ok(object(vec![("node", string(&call.node))]))
}
