use super::{Engine, MAIN, Part, Place, placed, rules::Rules};
use crate::dispatch::{self, Moment, Reach, Started, listened};
use json::Value;
use runtime::{Reply, held};
use sdk::hook::{Event, HookResult, Llm, TurnRef};
use sdk::{Front, Message, Role, Turn};

#[derive(Clone, Copy)]
pub(crate) struct Seat<'s> {
    pub(crate) thread: &'s str,
    pub(crate) main: bool,
    pub(crate) front: &'s dyn Front,
    pub(crate) started: &'s Started,
    pub(crate) messages: &'s [Message],
    pub(crate) root: &'s str,
}

struct Reaching<'r> {
    engine: &'r Engine<'r>,
    seat: &'r Seat<'r>,
}

impl Reach for Reaching<'_> {
    fn messages(&self) -> Vec<Message> {
        self.seat.messages.to_vec()
    }

    fn skills(&self) -> Vec<String> {
        held(self.engine.gate).loaded()
    }

    fn llm(&self, started: &Started, request: Llm) -> Result<String, String> {
        let consulted = self.engine.consult(self.seat, started, request);
        consulted.map_err(|refusal| refusal.message)
    }

    fn tool(&self, started: &Started, name: &str, args: &Value) -> Result<String, String> {
        self.engine.hook_tool(self.seat, started, name, args)
    }
}

impl Engine<'_> {
    pub(crate) fn seat<'s>(&'s self, messages: &'s [Message]) -> Seat<'s> {
        Seat {
            thread: MAIN,
            main: true,
            front: self.host.front,
            started: &[],
            messages,
            root: &self.host.root,
        }
    }

    pub(crate) fn hooked(&self, name: &str) -> bool {
        listened(&self.parts.hooks, name)
    }

    pub(crate) fn fire(&self, seat: &Seat, event: &Event) -> HookResult {
        if !self.hooked(event.name()) {
            return HookResult::default();
        }
        let tools = placed(self.host, seat.front, seat.thread, seat.root);
        let reach = Reaching { engine: self, seat };
        let made = held(self.spend).count().saturating_sub(self.begun.from);
        let moment = Moment {
            hooks: &self.parts.hooks,
            front: seat.front,
            session: self.conversation,
            metadata: self.metadata,
            turn: TurnRef {
                number: self.turn,
                started_ms: self.begun.at_ms,
                calls: made as u64,
            },
            thread: seat.thread,
            main: seat.main,
            tools: &tools,
            started: seat.started,
            reach: &reach,
        };
        dispatch::fire(&moment, event)
    }

    pub(crate) fn answered(&self, seat: &Seat, label: &str, turn: &Turn, reply: &Reply) {
        if !self.hooked("PostModelCall") {
            return;
        }
        let message = Message {
            role: Role::Assistant,
            blocks: reply.blocks.clone(),
        };
        let model = reply.served.as_deref().unwrap_or(&turn.model);
        let event = Event::PostModelCall {
            label,
            model,
            reply: &message,
            stop: reply.stop,
            usage: &reply.usage,
            cost: self.priced(&turn.model, &reply.usage),
        };
        self.fire(seat, &event);
    }

    fn hook_tool(
        &self,
        seat: &Seat,
        started: &Started,
        name: &str,
        args: &Value,
    ) -> Result<String, String> {
        let hook = started.last().map_or("", |(hook, _)| hook.as_str());
        let who = format!("hook {hook}");
        let place = Place {
            root: Some(seat.root.to_string()),
            started_by: started.to_vec(),
            ..Place::default()
        };
        let main = self.parts.agents[0].as_ref();
        let front = seat.front;
        let done = self.with_system(main, front, (Part::Main, &who), &place, "", |job| {
            let mut rules = Rules::new(self, front, false, false, &who, &place);
            runtime::single(job, &who, name, args, &mut rules)
        });
        let output = done.map_err(|refusal| refusal.message)??;
        Ok(output.text)
    }
}
