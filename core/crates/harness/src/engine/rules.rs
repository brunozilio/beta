mod fired;

use super::{Account, Engine, Place};
use json::Value;
use runtime::{Answered, Control, Ran, held};
use sdk::hook::{Event, HookResult, Update};
use sdk::{Agent, Attempt, Decision, Front, Message, Past, Turn};

pub struct Rules<'a> {
    engine: &'a Engine<'a>,
    account: &'a Account,
    front: &'a dyn Front,
    main: bool,
    agent: &'a dyn Agent,
    who: &'a str,
    place: &'a Place,
    seen: Vec<Message>,
    sent_back: Vec<String>,
    before: Option<HookResult>,
    posted: Option<HookResult>,
    told: Vec<(String, String, String)>,
}

impl<'a> Rules<'a> {
    pub fn new(
        (engine, account): (&'a Engine<'a>, &'a Account),
        front: &'a dyn Front,
        main: bool,
        agent: &'a dyn Agent,
        who: &'a str,
        place: &'a Place,
    ) -> Self {
        Rules {
            engine,
            account,
            front,
            main,
            agent,
            who,
            place,
            seen: Vec::new(),
            sent_back: Vec::new(),
            before: None,
            posted: None,
            told: Vec::new(),
        }
    }
}

impl Rules<'_> {
    fn heard(&self) -> Option<String> {
        self.front.heard(self.who)
    }

    fn edits(&self, name: &str) -> bool {
        let mut tools = self.engine.parts.tools.iter();
        tools.any(|tool| tool.name() == name && tool.edits())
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
        if let Some(Update::Args(_)) = hooked.update {
            return Decision::Deny(fired::rewritten_again(attempt.tool));
        }
        self.tell(attempt, hooked.context.clone());
        if let Some(reason) = hooked.block {
            return Decision::Deny(reason);
        }
        if self.agent.read_only() && !attempt.read_only {
            return Decision::Deny(crate::notes::READ_ONLY.to_string());
        }
        let engine = self.engine;
        let loaded = held(engine.gate).loaded();
        let offered = engine.parts.skills_for(self.agent);
        let decision = crate::gate::judge(&loaded, &offered, attempt);
        let decision = fired::lifted(decision, &hooked);
        let asks = matches!(decision, Decision::Ask | Decision::Confirm(_));
        if asks && self.front.attended() {
            held(&engine.activity).asked += 1;
        }
        decision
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
        let told = self.told(&past);
        let context = posted.context;
        let heard = if main { None } else { self.heard() };
        held(engine.gate).record(past);
        let notes = told.into_iter().chain(context).chain(heard);
        joined(notes.collect())
    }

    fn turn(&mut self, made: usize) -> Result<(), String> {
        match self.fire(&Event::PreModelCall { calls: made }).block {
            Some(reason) => Err(reason),
            None => Ok(()),
        }
    }

    fn calling(&mut self, messages: &[Message]) {
        if self.main {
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
        self.fire(&Event::StepEnd { reading: &reading }).context
    }

    fn spent(&mut self, started_ms: i64, turn: &Turn, answered: &Answered) {
        let who = (self.who, self.account);
        let call = self.engine.metered(who, started_ms, turn, answered);
        if let (Ok(reply), Some(call)) = (&answered.reply, call) {
            let seat = self.seat();
            self.engine.answered(&seat, (self.who, turn, reply), &call);
        }
    }

    fn ran(&mut self, ran: &Ran) {
        if self.main && self.edits(ran.tool) {
            let mut activity = held(&self.engine.activity);
            activity.first_edit.get_or_insert(ran.started_ms);
        }
        self.engine.tool(self.who, ran);
    }

    fn stopping(&mut self, text: &str) -> Option<String> {
        if !self.main
            && let Some(heard) = self.heard()
        {
            return Some(heard);
        }
        if let Some(reason) = self.sent_back(text) {
            return Some(reason);
        }
        None
    }
}

fn joined(notes: Vec<String>) -> Option<String> {
    (!notes.is_empty()).then(|| notes.join("\n\n"))
}
