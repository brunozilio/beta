use super::Engine;
use crate::codec::string;
use crate::hooks::{Said, When};
use json::Value;
use runtime::{Control, Reply, held};
use sdk::{Attempt, Block, Decision, Front, Message, Past, Refusal};

const SEEING: [&str; 2] = ["advisor", "agent"];
const MAX_TURNS: usize = 100;

fn own(attempt: &Attempt, granted: &[String]) -> bool {
    !granted.is_empty()
        && !attempt.paths.is_empty()
        && attempt.paths.iter().all(|path| granted.contains(path))
}

pub struct Rules<'a> {
    engine: &'a Engine<'a>,
    front: &'a dyn Front,
    main: bool,
    read_only: bool,
    stopped: bool,
    who: &'a str,
    model: &'a str,
}

impl<'a> Rules<'a> {
    pub fn new(
        engine: &'a Engine<'a>,
        front: &'a dyn Front,
        main: bool,
        read_only: bool,
        who: &'a str,
        model: &'a str,
    ) -> Self {
        Rules {
            engine,
            front,
            main,
            read_only,
            stopped: false,
            who,
            model,
        }
    }
}

impl Rules<'_> {
    fn heard(&self) -> Option<String> {
        let heard = self.front.heard(self.who);
        if heard.is_empty() {
            return None;
        }
        let words = heard.join("\n\n");
        Some(format!("{}\n\n{words}", self.engine.parts.prompts.heard))
    }

    fn hooked(&self, past: &Past, text: &str) -> Option<String> {
        let args = json::parse(&past.args).unwrap_or(Value::Null);
        let fields = vec![
            ("tool", string(&past.tool)),
            ("args", args),
            ("ok", Value::Bool(past.ok)),
            ("result", string(text)),
        ];
        match self.engine.hooks(When::AfterTool, Some(&past.tool), fields) {
            Said::Blocked(said) | Said::Context(said) => Some(said),
            Said::Quiet => None,
        }
    }
}

impl Control for Rules<'_> {
    fn judge(&mut self, attempt: &Attempt) -> Decision {
        if self.read_only && !attempt.read_only {
            return Decision::Deny(self.engine.parts.prompts.read_only.to_string());
        }
        let engine = self.engine;
        let granted: Vec<String> = self
            .main
            .then(|| engine.granted())
            .flatten()
            .into_iter()
            .collect();
        let attempt = &Attempt {
            granted: &granted,
            ..*attempt
        };
        let gate = held(engine.gate);
        let decision = match own(attempt, &granted) {
            true => gate
                .check(&engine.parts.guardrails, attempt)
                .map_or_else(Decision::Deny, |()| Decision::Allow),
            false => gate.judge(
                &engine.parts.guardrails,
                engine.mode(),
                &engine.parts.skills,
                attempt,
            ),
        };
        drop(gate);
        if !self.main || matches!(decision, Decision::Deny(_)) {
            return decision;
        }
        let fields = vec![
            ("tool", string(attempt.tool)),
            ("args", attempt.args.clone()),
        ];
        match engine.hooks(When::BeforeTool, Some(attempt.tool), fields) {
            Said::Blocked(reason) => Decision::Deny(reason),
            Said::Context(_) | Said::Quiet => decision,
        }
    }

    fn always(&mut self, tool: &str) {
        held(self.engine.gate).always(tool);
    }

    fn after(&mut self, past: Past, text: &str) -> Option<String> {
        let engine = self.engine;
        let main = self.main;
        let said = main.then(|| self.hooked(&past, text)).flatten();
        let args = json::parse(&past.args).unwrap_or(Value::Null);
        let path = args.get("path").and_then(Value::as_str);
        let reminded = match main && path.is_some_and(|path| engine.own(path)) {
            true => Vec::new(),
            false => engine.remind(|reminder, ctx| reminder.after(ctx, &past, main)),
        };
        if main {
            engine.relay_asks();
        }
        let letters = if main {
            engine.letters()
        } else {
            self.heard().into_iter().collect()
        };
        held(engine.gate).record(past);
        let notes: Vec<String> = said.into_iter().chain(reminded).chain(letters).collect();
        (!notes.is_empty()).then(|| notes.join("\n\n"))
    }

    fn turn(&mut self, made: usize) -> Result<(), String> {
        if made < MAX_TURNS {
            return Ok(());
        }
        Err(self.engine.parts.prompts.turns.to_string())
    }

    fn calling(&mut self, messages: &[Message]) {
        let wanted = |block: &Block| matches!(block, Block::ToolUse { name, .. } if SEEING.contains(&name.as_str()));
        let last = messages
            .last()
            .map_or(&[][..], |message| &message.blocks[..]);
        if self.main && last.iter().any(wanted) {
            *held(&self.engine.seen) = messages.to_vec();
        }
    }

    fn preparing(&mut self, messages: &mut Vec<Message>) {
        if self.main {
            self.engine.adopt_edit(messages);
            self.engine.point(messages);
        }
    }

    fn stepped(&mut self, messages: &[Message]) {
        if self.main {
            let _ = self.engine.keep(messages);
            self.engine.mirror(messages);
        }
    }

    fn closing(&mut self) -> Option<String> {
        if !self.main {
            return None;
        }
        let reading = self.engine.reading(self.who);
        let said = self.engine.remind(|reminder, _| reminder.stepped(&reading));
        (!said.is_empty()).then(|| said.join("\n\n"))
    }

    fn spent(&mut self, started_ms: i64, reply: Result<&Reply, &Refusal>) {
        if self.main {
            self.engine.answered(reply.is_ok());
        }
        self.engine.metered(self.who, self.model, started_ms, reply);
    }

    fn ran(&mut self, tool: &str, ok: bool, started_ms: i64) {
        self.engine.tool(self.who, tool, ok, started_ms);
    }

    fn stopping(&mut self, text: &str) -> Option<String> {
        if !self.main {
            return self.heard();
        }
        let reminded = self
            .engine
            .remind(|reminder, ctx| reminder.stopping(ctx, text));
        if !reminded.is_empty() {
            return Some(reminded.join("\n\n"));
        }
        if self.stopped {
            return None;
        }
        match self
            .engine
            .hooks(When::Stop, None, vec![("answer", string(text))])
        {
            Said::Blocked(reason) => {
                self.stopped = true;
                Some(reason)
            }
            Said::Context(_) | Said::Quiet => None,
        }
    }
}
