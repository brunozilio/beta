use super::Engine;
use crate::codec::string;
use crate::hooks::{Said, When};
use json::Value;
use runtime::{Answered, Control, Ran, held};
use sdk::{Attempt, Block, Decision, Front, Message, Past, Turn};

const SEEING: [&str; 2] = ["Advisor", "Agent"];
const MAX_TURNS: usize = 100;
const EDITS: [&str; 2] = ["Edit", "Write"];

pub struct Rules<'a> {
    engine: &'a Engine<'a>,
    front: &'a dyn Front,
    main: bool,
    read_only: bool,
    stopped: bool,
    who: &'a str,
}

impl<'a> Rules<'a> {
    pub fn new(
        engine: &'a Engine<'a>,
        front: &'a dyn Front,
        main: bool,
        read_only: bool,
        who: &'a str,
    ) -> Self {
        Rules {
            engine,
            front,
            main,
            read_only,
            stopped: false,
            who,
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
        let decision = held(engine.gate).judge(
            &engine.parts.guardrails,
            engine.mode(),
            &engine.parts.skills,
            attempt,
        );
        if !self.main || matches!(decision, Decision::Deny(_)) {
            return decision;
        }
        let fields = vec![
            ("tool", string(attempt.tool)),
            ("args", attempt.args.clone()),
        ];
        let decision = match engine.hooks(When::BeforeTool, Some(attempt.tool), fields) {
            Said::Blocked(reason) => Decision::Deny(reason),
            Said::Context(_) | Said::Quiet => decision,
        };
        let asks = matches!(decision, Decision::Ask | Decision::Confirm(_));
        if asks && self.front.attended() {
            held(&engine.activity).asked += 1;
        }
        decision
    }

    fn always(&mut self, tool: &str) {
        held(self.engine.gate).always(tool);
    }

    fn after(&mut self, past: Past, text: &str) -> Option<String> {
        let engine = self.engine;
        let main = self.main;
        let said = main.then(|| self.hooked(&past, text)).flatten();
        let reminded = engine.remind(|reminder, ctx| {
            let after = reminder.after(ctx, &past, main);
            let output = reminder.output(ctx, &past, text, main);
            joined(after.into_iter().chain(output).collect())
        });
        if main {
            engine.relay_asks();
        }
        let letters = if main {
            engine.letters()
        } else {
            self.heard().into_iter().collect()
        };
        let moved = main.then(|| engine.mode_change()).flatten();
        held(engine.gate).record(past);
        let notes = said.into_iter().chain(reminded).chain(letters);
        joined(notes.chain(moved).collect())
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

    fn stepped(&mut self, messages: &[Message]) {
        if self.main {
            let _ = self.engine.keep(messages);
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

    fn spent(&mut self, started_ms: i64, turn: &Turn, answered: &Answered) {
        self.engine.metered(self.who, started_ms, turn, answered);
    }

    fn ran(&mut self, ran: &Ran) {
        if self.main && EDITS.contains(&ran.tool) {
            let mut activity = held(&self.engine.activity);
            activity.first_edit.get_or_insert(ran.started_ms);
        }
        self.engine.tool(self.who, ran);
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

fn joined(notes: Vec<String>) -> Option<String> {
    (!notes.is_empty()).then(|| notes.join("\n\n"))
}
