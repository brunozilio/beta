mod fired;

use super::{Engine, Place};
use crate::codec::string;
use crate::hooks::{Said, When};
use json::Value;
use runtime::{Answered, Control, Ran, held};
use sdk::hook::{Event, HookResult, Update};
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
    place: &'a Place,
    seen: Vec<Message>,
    sent_back: bool,
    before: Option<HookResult>,
    posted: Option<HookResult>,
}

impl<'a> Rules<'a> {
    pub fn new(
        engine: &'a Engine<'a>,
        front: &'a dyn Front,
        main: bool,
        read_only: bool,
        who: &'a str,
        place: &'a Place,
    ) -> Self {
        Rules {
            engine,
            front,
            main,
            read_only,
            stopped: false,
            who,
            place,
            seen: Vec::new(),
            sent_back: false,
            before: None,
            posted: None,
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
    fn rewrite(&mut self, attempt: &Attempt) -> Option<Value> {
        let mut hooked = self.before(attempt);
        match hooked.update.take() {
            Some(Update::Args(args)) => Some(args),
            _ => {
                self.before = Some(hooked);
                None
            }
        }
    }

    fn judge(&mut self, attempt: &Attempt) -> Decision {
        let hooked = match self.before.take() {
            Some(hooked) => hooked,
            None => self.before(attempt),
        };
        if let Some(reason) = hooked.block {
            return Decision::Deny(reason);
        }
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
            return fired::lifted(decision, &hooked);
        }
        let fields = vec![
            ("tool", string(attempt.tool)),
            ("args", attempt.args.clone()),
        ];
        let decision = match engine.hooks(When::BeforeTool, Some(attempt.tool), fields) {
            Said::Blocked(reason) => Decision::Deny(reason),
            Said::Context(_) | Said::Quiet => fired::lifted(decision, &hooked),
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

    fn result(&mut self, past: &Past, text: &str) -> Option<String> {
        let mut posted = self.fire(&Event::PostToolUse { past, text });
        let replaced = match posted.update.take() {
            Some(Update::Text(text)) => Some(text),
            _ => None,
        };
        self.posted = Some(posted);
        replaced
    }

    fn groups(&mut self, calls: &[Attempt]) -> Option<Vec<Vec<usize>>> {
        if !self.engine.hooked("PreToolBatch") {
            return None;
        }
        match self.fire(&Event::PreToolBatch { calls }).update {
            Some(Update::Groups(groups)) => Some(groups),
            _ => None,
        }
    }

    fn after(&mut self, past: Past, text: &str) -> Option<String> {
        let engine = self.engine;
        let main = self.main;
        let posted = match self.posted.take() {
            Some(posted) => posted,
            None => self.fire(&Event::PostToolUse { past: &past, text }),
        };
        let context = posted.context;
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
        let notes = context
            .into_iter()
            .chain(said)
            .chain(reminded)
            .chain(letters);
        joined(notes.chain(moved).collect())
    }

    fn turn(&mut self, made: usize) -> Result<(), String> {
        if made >= MAX_TURNS {
            return Err(self.engine.parts.prompts.turns.to_string());
        }
        match self.fire(&Event::PreModelCall { calls: made }).block {
            Some(reason) => Err(reason),
            None => Ok(()),
        }
    }

    fn calling(&mut self, messages: &[Message]) {
        let wanted = |block: &Block| matches!(block, Block::ToolUse { name, .. } if SEEING.contains(&name.as_str()));
        let last = messages
            .last()
            .map_or(&[][..], |message| &message.blocks[..]);
        if self.main && last.iter().any(wanted) {
            *held(&self.engine.seen) = messages.to_vec();
        }
        self.see(messages);
    }

    fn stepped(&mut self, messages: &[Message]) {
        self.see(messages);
        if self.main {
            let _ = self.engine.keep(messages);
        }
    }

    fn closing(&mut self) -> Option<String> {
        let reading = self.engine.reading(self.who);
        let context = self.fire(&Event::StepEnd { reading: &reading }).context;
        if !self.main {
            return context;
        }
        let said = self.engine.remind(|reminder, _| reminder.stepped(&reading));
        joined(context.into_iter().chain(said).collect())
    }

    fn spent(&mut self, started_ms: i64, turn: &Turn, answered: &Answered) {
        self.engine.metered(self.who, started_ms, turn, answered);
        if let Ok(reply) = &answered.reply {
            let seat = self.seat();
            self.engine.answered(&seat, self.who, turn, reply);
        }
    }

    fn ran(&mut self, ran: &Ran) {
        if self.main && EDITS.contains(&ran.tool) {
            let mut activity = held(&self.engine.activity);
            activity.first_edit.get_or_insert(ran.started_ms);
        }
        self.engine.tool(self.who, ran);
    }

    fn stopping(&mut self, text: &str) -> Option<String> {
        let reminded = match self.main {
            true => joined(
                self.engine
                    .remind(|reminder, ctx| reminder.stopping(ctx, text)),
            ),
            false => self.heard(),
        };
        if reminded.is_some() {
            return reminded;
        }
        if let Some(reason) = self.sent_back(text) {
            return Some(reason);
        }
        if !self.main || self.stopped {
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
