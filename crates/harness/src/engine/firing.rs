use super::{Engine, MAIN, Part, Place, placed, rules::Rules};
use crate::dispatch::{self, Moment, Reach, Started};
use json::Value;
use runtime::{Reply, held};
use sdk::hook::{Event, HookResult, Llm, SpanRef, TurnRef, Update, Work};
use sdk::{Front, Message, Role, Show, Turn};

const ANSWERING: [&str; 2] = ["ModelRequest", "ModelStream"];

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

    fn agent(&self, started: &Started, name: &str, prompt: &str) -> Result<String, String> {
        self.engine.hook_agent(started, name, prompt)
    }

    fn searches(&self) -> bool {
        self.engine.searches()
    }

    fn search(&self, query: &str) -> Result<Vec<sdk::Hit>, String> {
        self.engine.search(query)
    }

    fn threads(&self) -> Vec<sdk::hook::Thread> {
        held(self.engine.threads).listed()
    }

    fn tell(&self, thread: &str, message: &str) -> Result<String, String> {
        self.engine.carry(self.seat.front, thread, message)
    }

    fn work(&self, started: &Started, work: Work) -> Option<Work> {
        let (hook, event) = started
            .last()
            .map_or(("", ""), |(hook, event)| (hook.as_str(), event.as_str()));
        let (name, args) = match work {
            Work::Message(text) => {
                held(self.engine.woken).push(text);
                return None;
            }
            _ if ANSWERING.contains(&event) => {
                let note = format!(
                    "The {hook} hook asked for work at {event}, while the model answers; only a message is taken there, so ask for a tool or an agent from PostModelCall on"
                );
                self.seat.front.show(&Show::Note(&note));
                return None;
            }
            Work::Tool { tool, args } => (tool, args),
            Work::Agent { agent, prompt } => {
                let args = json::Value::Object(vec![
                    (
                        "description".to_string(),
                        json::Value::String(format!("asked by the {hook} hook")),
                    ),
                    ("prompt".to_string(), json::Value::String(prompt)),
                    ("subagent_type".to_string(), json::Value::String(agent)),
                ]);
                ("Agent".to_string(), args)
            }
        };
        if let Err(problem) = self.engine.hook_tool(self.seat, started, &name, &args) {
            let note =
                format!("The {name} call the {hook} hook asked for at {event} failed: {problem}");
            self.seat.front.show(&Show::Note(&note));
        }
        None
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
        let own = self.parts.agents.iter().flat_map(|agent| agent.hooks());
        own.chain(&self.parts.hooks)
            .any(|hook| hook.event() == name)
    }

    pub(crate) fn fire(&self, seat: &Seat, event: &Event) -> HookResult {
        if !self.hooked(event.name()) {
            return HookResult::default();
        }
        self.firing(seat, |moment| dispatch::fire(moment, event))
    }

    pub(crate) fn fire_each(&self, seat: &Seat, event: &Event) -> (HookResult, Vec<Update>) {
        self.firing(seat, |moment| dispatch::each(moment, event))
    }

    pub(crate) fn sent_back(
        &self,
        seat: &Seat,
        answer: &str,
        done: &[String],
    ) -> Vec<(String, String)> {
        if !self.hooked("Stop") {
            return Vec::new();
        }
        let event = Event::Stop { answer };
        self.firing(seat, |moment| dispatch::sent_back(moment, &event, done))
    }

    fn firing<T>(&self, seat: &Seat, work: impl FnOnce(&Moment) -> T) -> T {
        let tools = placed(self.host, seat.front, seat.thread, seat.root);
        let reach = Reaching { engine: self, seat };
        let made = held(self.spend).count().saturating_sub(self.begun.from);
        let scope = self.trail.parent(seat.thread);
        let moment = Moment {
            hooks: &self.parts.hooks,
            own: self.own_hooks(seat.thread),
            front: seat.front,
            session: self.conversation,
            metadata: self.metadata,
            task: self.task,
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
            span: SpanRef {
                trace: &scope.trace,
                id: &scope.span,
                tracer: self.host.tracer.filter(|_| !scope.trace.is_empty()),
            },
        };
        work(&moment)
    }

    pub(crate) fn answered(
        &self,
        seat: &Seat,
        (label, turn, reply): (&str, &Turn, &Reply),
        call: &sdk::spend::Call,
    ) {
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
            call,
        };
        self.fire(seat, &event);
    }

    pub(super) fn hook_tool(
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
