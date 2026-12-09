pub mod catalog;
pub mod chat;
pub mod cloud_code;
pub mod common;
pub mod event_stream;
pub mod messages;
pub mod responses;
pub mod text_calls;

use crate::jv::Jv;
use json::Value;
use sdk::ports::Random;
use sdk::{
    Config, EncodeInput, Event, Frame, Framing, Kind, Model, Refusal, Refused, Request, State, Turn,
};

pub type Step<T = ()> = Result<T, Refusal>;

pub fn fail<T>(kind: Kind, message: impl Into<String>) -> Step<T> {
    Err(Refusal::new(kind, message))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    Messages,
    Responses,
    Chat,
    CloudCode,
    EventStream,
    TextCalls,
}

enum Machine {
    Messages(messages::Fold),
    Responses(responses::Fold),
    Chat(chat::Fold),
    CloudCode(cloud_code::Fold),
    EventStream(event_stream::Fold),
    TextCalls(text_calls::Fold),
}

pub struct Fold {
    machine: Machine,
    failed: bool,
}

impl Machine {
    fn over(&self) -> bool {
        match self {
            Machine::Messages(fold) => fold.over,
            Machine::Responses(fold) => fold.over,
            Machine::Chat(fold) => fold.over,
            Machine::CloudCode(fold) => fold.over,
            Machine::EventStream(fold) => fold.over,
            Machine::TextCalls(fold) => fold.over(),
        }
    }

    fn step(&mut self, frame: &Frame, out: &mut Vec<Event>) -> Step {
        match self {
            Machine::Messages(fold) => messages::step(fold, frame, out),
            Machine::Responses(fold) => responses::step(fold, frame, out),
            Machine::Chat(fold) => chat::step(fold, frame, out),
            Machine::CloudCode(fold) => cloud_code::step(fold, frame, out),
            Machine::EventStream(fold) => event_stream::step(fold, frame, out),
            Machine::TextCalls(fold) => text_calls::step(fold, frame, out),
        }
    }

    fn end(&mut self, out: &mut Vec<Event>) -> Step {
        match self {
            Machine::Messages(_) => messages::end(),
            Machine::Responses(_) => responses::end(),
            Machine::Chat(fold) => chat::end(fold, out),
            Machine::CloudCode(fold) => cloud_code::end(fold, out),
            Machine::EventStream(fold) => event_stream::end(fold, out),
            Machine::TextCalls(fold) => text_calls::end(fold, out),
        }
    }
}

impl Fold {
    pub fn new(wire: Wire, model: Option<&Model>, seed: String) -> Self {
        let machine = match wire {
            Wire::Messages => Machine::Messages(messages::Fold::default()),
            Wire::Responses => Machine::Responses(responses::Fold::default()),
            Wire::Chat => Machine::Chat(chat::Fold::new(seed)),
            Wire::CloudCode => Machine::CloudCode(cloud_code::Fold::default()),
            Wire::EventStream => Machine::EventStream(event_stream::Fold::new(model)),
            Wire::TextCalls => Machine::TextCalls(text_calls::Fold::new(seed, Vec::new())),
        };
        Fold {
            machine,
            failed: false,
        }
    }

    pub fn for_turn(wire: Wire, model: Option<&Model>, seed: String, turn: &Turn) -> Self {
        if wire != Wire::TextCalls {
            return Fold::new(wire, model, seed);
        }
        Fold {
            machine: Machine::TextCalls(text_calls::Fold::new(seed, text_calls::kinds_of(turn))),
            failed: false,
        }
    }

    fn over(&self) -> bool {
        self.failed || self.machine.over()
    }

    fn run(&mut self, frames: &[Frame], end: bool, out: &mut Vec<Event>) -> Step {
        for frame in frames {
            self.machine.step(frame, out)?;
            if self.over() {
                return Ok(());
            }
        }
        if end { self.machine.end(out) } else { Ok(()) }
    }
}

pub fn frame_with(state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
    let fold = state.get_mut::<Fold>()?;
    let mut out = Vec::new();
    if fold.over() {
        return Ok(out);
    }
    if let Err(refusal) = fold.run(frames, end, &mut out) {
        out.push(Event::Error(refusal));
        fold.failed = true;
    }
    Ok(out)
}

impl Wire {
    pub fn framing(self) -> Framing {
        match self {
            Wire::EventStream => Framing::Binary,
            _ => Framing::Sse,
        }
    }

    pub fn effort(self, effort: &str) -> String {
        match self {
            Wire::CloudCode => cloud_code::level(effort).to_string(),
            _ => effort.to_string(),
        }
    }

    pub fn body(self, turn: &Turn, random: &dyn Random) -> Value {
        match self {
            Wire::Messages => messages::body(turn),
            Wire::Responses => responses::body(turn),
            Wire::Chat | Wire::TextCalls => chat::body(turn),
            Wire::CloudCode => cloud_code::body(turn, &random.uuid()),
            Wire::EventStream => event_stream::body(turn),
        }
    }

    pub fn classify(self, status: u16, text: &str) -> Refusal {
        match self {
            Wire::Messages => messages::classify(status, text),
            Wire::Responses => responses::classify(status, text),
            Wire::Chat | Wire::TextCalls => chat::classify(status, text),
            Wire::CloudCode => cloud_code::classify(status, text),
            Wire::EventStream => event_stream::classify(status, text),
        }
    }
}

pub trait Hooks {
    fn wire(&self, model: Option<&Model>) -> Wire;
    fn path(&self, config: &Config, model: Option<&Model>, body: &Value) -> String;
    fn headers(&self, config: &Config) -> Vec<(String, String)>;

    fn shape(
        &self,
        _model: Option<&Model>,
        _body: &mut Value,
        _effort: &str,
        _turn: &Turn,
    ) -> Result<(), String> {
        Ok(())
    }

    fn bind(&self, _config: &Config, body: Value) -> Value {
        body
    }

    fn turn_headers(&self, _model: Option<&Model>, _body: &Value) -> Vec<(String, String)> {
        Vec::new()
    }

    fn web_search(&self, _model: &str) -> Option<Value> {
        None
    }

    fn in_conversation(&self, _model: &str) -> bool {
        false
    }
}

pub fn encode_with(
    hooks: &dyn Hooks,
    input: &EncodeInput,
    random: &dyn Random,
) -> Result<Request, String> {
    let wire = hooks.wire(input.model);
    let turn = input.turn;
    let mut body = wire.body(turn, random);
    if let Some(native) = hooks.web_search(&turn.model) {
        common::native_search(&native, &mut body);
    }
    if !hooks.in_conversation(&turn.model) {
        common::into_tools(&mut body);
    }
    hooks.shape(input.model, &mut body, &wire.effort(&turn.effort), turn)?;
    let extra = hooks.turn_headers(input.model, &body);
    let url = format!(
        "{}{}",
        input.base,
        hooks.path(input.config, input.model, &body)
    );
    let body = hooks.bind(input.config, body);
    let mut headers = hooks.headers(input.config);
    headers.extend(extra);
    Ok(Request {
        url,
        headers,
        body,
        state: State::new(Fold::for_turn(wire, input.model, random.token(8), turn)),
        framing: wire.framing(),
    })
}

pub fn classify_with(classify: fn(u16, &str) -> Refusal, refused: &Refused) -> Refusal {
    let mut refusal = classify(refused.status, refused.body);
    refusal.retry_after_ms = common::retry_after_ms(refused.headers);
    refusal
}

pub fn expect_object(value: &Value, what: &str) -> Result<(), String> {
    if value.is_object() {
        Ok(())
    } else {
        Err(format!(
            "{what} is not an object; check the provider's answer"
        ))
    }
}

#[cfg(test)]
pub mod testing;
