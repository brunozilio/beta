use super::Engine;
use super::background::{UNVERIFIED_SERVER, unverified};
use crate::codec::string;
use crate::hooks::{self, Said, When};
use json::Value;
use runtime::Control;
use sdk::{Attempt, Decision, Past};

const READ_ONLY: &str = "this agent only reads; report what should change instead of changing it";

pub struct Rules<'a> {
    engine: &'a Engine<'a>,
    main: bool,
    read_only: bool,
    stopped: bool,
    reminded: bool,
}

impl<'a> Rules<'a> {
    pub fn new(engine: &'a Engine<'a>, main: bool, read_only: bool) -> Self {
        Rules {
            engine,
            main,
            read_only,
            stopped: false,
            reminded: false,
        }
    }
}

impl Control for Rules<'_> {
    fn judge(&mut self, attempt: &Attempt) -> Decision {
        if self.read_only && !attempt.read_only {
            return Decision::Deny(READ_ONLY.to_string());
        }
        let engine = self.engine;
        let decision = engine.gate.borrow().judge(engine.mode(), attempt);
        if !self.main || matches!(decision, Decision::Deny(_)) {
            return decision;
        }
        let fields = vec![
            ("tool", string(attempt.tool)),
            ("args", attempt.args.clone()),
        ];
        match hooks::run(engine, When::BeforeTool, Some(attempt.tool), fields) {
            Said::Blocked(reason) => Decision::Deny(reason),
            Said::Context(_) | Said::Quiet => decision,
        }
    }

    fn always(&mut self, tool: &str) {
        self.engine.gate.borrow_mut().always(tool);
    }

    fn after(&mut self, past: Past, text: &str) -> Option<String> {
        let args = json::parse(&past.args).unwrap_or(Value::Null);
        let path = args.get("path").and_then(Value::as_str).map(str::to_string);
        let fields = vec![
            ("tool", string(&past.tool)),
            ("args", args),
            ("ok", Value::Bool(past.ok)),
            ("result", string(text)),
        ];
        let tool = past.tool.clone();
        let engine = self.engine;

        let mut watch = engine.watch.borrow_mut();
        if past.ok {
            watch.ran(engine.host.files, &engine.host.root, &tool, path.as_deref());
        }
        let step = watch.step(&tool).filter(|_| self.main);
        drop(watch);
        self.engine.gate.borrow_mut().record(past);
        if !self.main {
            return None;
        }
        let said = match hooks::run(self.engine, When::AfterTool, Some(&tool), fields) {
            Said::Blocked(said) | Said::Context(said) => vec![said],
            Said::Quiet => Vec::new(),
        };
        let notes: Vec<String> = said
            .into_iter()
            .chain(self.engine.finished())
            .chain(step)
            .collect();
        (!notes.is_empty()).then(|| notes.join("\n\n"))
    }

    fn stopping(&mut self, text: &str) -> Option<String> {
        if !self.main {
            return None;
        }
        if !self.reminded && unverified(self.engine.host.shell, text) {
            self.reminded = true;
            return Some(UNVERIFIED_SERVER.to_string());
        }
        if self.stopped {
            return None;
        }
        match hooks::run(
            self.engine,
            When::Stop,
            None,
            vec![("answer", string(text))],
        ) {
            Said::Blocked(reason) => {
                self.stopped = true;
                Some(reason)
            }
            Said::Context(_) | Said::Quiet => None,
        }
    }
}
