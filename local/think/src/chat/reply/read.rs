use super::marks::{hold_partial, unmark};
use super::{
    ARGUMENT_TAGS, CALL_CLOSE, CALL_OPEN, Event, KEY_OPEN, LONGEST_NAME, NAME_SPACE, Open, Reply,
    State, THINK_CLOSE, VALUE_CLOSE, VALUE_ENDS, call_name, next_tag,
};
use crate::chat::python;
use json::Value;

impl Reply {
    pub(super) fn read(&mut self, text: &str) {
        if self.start.is_none() && self.rejected.is_none() {
            self.text = self.pending.clone();
        }
        self.pending.push_str(text);
        self.text.push_str(text);
        while !self.pending.is_empty() {
            if self.state == State::Content {
                self.settle();
            }
            let waiting = match self.state {
                State::Content => self.content(),
                State::Name => self.name(),
                State::Arguments => self.arguments(),
                State::Parameter => self.parameter(),
                State::Value => self.value(),
                State::Closing => self.closing(),
            };
            if waiting {
                break;
            }
        }
        if self.state == State::Content {
            self.settle();
        }
    }

    fn consumed(&self) -> usize {
        self.text.len() - self.pending.len()
    }

    fn content(&mut self) -> bool {
        let tags = self.tags();
        let Some((start, tag)) = next_tag(&self.pending, tags) else {
            let (ready, held) = hold_partial(&self.pending, tags);
            let (ready, held) = (ready.to_string(), held.to_string());
            self.emit(ready);
            self.pending = held;
            return true;
        };
        let before = self.pending.get(..start).unwrap_or_default().to_string();
        self.emit(before);
        if tag != THINK_CLOSE {
            self.start = Some(self.consumed() + start);
            self.state = State::Name;
        }
        self.pending.drain(..start + tag.len());
        false
    }

    fn take_name(&mut self, keep: bool) -> Option<String> {
        let window = self.pending.char_indices().nth(LONGEST_NAME + 1);
        let window = window.map_or(self.pending.len(), |(at, _)| at);
        let Some(index) = self.pending.get(..window).and_then(|head| head.find('>')) else {
            let short = self.pending.chars().count() < LONGEST_NAME + 1;
            return (!short).then(String::new);
        };
        let name = self.pending.get(..index).unwrap_or_default().to_string();
        self.pending.drain(..if keep { index } else { index + 1 });
        Some(name)
    }

    fn name(&mut self) -> bool {
        let Some(name) = self.take_name(true) else {
            return true;
        };
        self.begin_call(&name);
        false
    }

    pub(super) fn begin_call(&mut self, name: &str) {
        let (Some(written), Some(tools)) = (call_name(name), self.tools.as_ref()) else {
            self.not_a_call(name);
            return;
        };
        let function = tools.declared(&written).unwrap_or(written);
        let (parameters, other) = tools.of(&function);
        self.open = Some(Open {
            name: function,
            fragments: vec!["{".to_string()],
            parameters,
            other,
            ..Open::default()
        });
        self.state = State::Arguments;
    }

    fn not_a_call(&mut self, name: &str) {
        self.state = State::Content;
        self.start = None;
        self.open = None;
        self.emit(format!("{CALL_OPEN}{name}"));
    }

    fn arguments(&mut self) -> bool {
        let Some((start, tag)) = next_tag(&self.pending, &ARGUMENT_TAGS) else {
            self.pending = hold_partial(&self.pending, &ARGUMENT_TAGS).1.to_string();
            return true;
        };
        self.pending.drain(..start + tag.len());
        if tag == KEY_OPEN {
            self.state = State::Parameter;
            return false;
        }
        self.finish_call();
        if tag == CALL_CLOSE {
            self.state = State::Content;
        }
        false
    }

    fn parameter(&mut self) -> bool {
        let Some(name) = self.take_name(false) else {
            return true;
        };
        if let Some(open) = self.open.as_mut() {
            open.begin(&name);
        }
        self.state = State::Value;
        false
    }

    fn value(&mut self) -> bool {
        let Some((start, _)) = next_tag(&self.pending, &VALUE_ENDS) else {
            let held = hold_partial(&self.pending, &VALUE_ENDS).1.len();
            let ready = self.pending.len() - held;
            let text: String = self.pending.drain(..ready).collect();
            if let Some(open) = self.open.as_mut() {
                open.put(&text);
            }
            return true;
        };
        let text: String = self.pending.drain(..start + VALUE_CLOSE.len()).collect();
        self.end_parameter(text.get(..start).unwrap_or_default());
        false
    }

    pub(super) fn end_parameter(&mut self, text: &str) {
        if let Some(open) = self.open.as_mut() {
            open.end(text);
        }
        self.state = State::Arguments;
    }

    fn closing(&mut self) -> bool {
        let rest = self.pending.trim_start_matches(NAME_SPACE);
        if let Some(after) = rest.strip_prefix(CALL_CLOSE) {
            self.pending = after.to_string();
        } else if CALL_CLOSE.starts_with(rest) {
            return true;
        }
        self.state = State::Content;
        false
    }

    pub(super) fn finish_call(&mut self) {
        self.state = State::Closing;
        let Some(mut open) = self.open.take() else {
            return;
        };
        open.fragments.push("}".to_string());
        let arguments = open.fragments.concat();
        let readable = matches!(json::parse(&arguments), Ok(Value::Object(_)));
        if !readable || open.name.is_empty() {
            self.rejected = self.start;
            return;
        }
        if self.sent == 0 {
            self.fragments.clear();
        }
        let text = |text: &str| Value::String(unmark(text));
        let function = vec![
            ("name".to_string(), text(&open.name)),
            ("arguments".to_string(), text(&arguments)),
        ];
        let id = format!("call_{}_{}", self.prefix, self.index);
        self.events.push(Event::Call(Value::Object(vec![
            ("index".to_string(), Value::Number(self.index as f64)),
            ("id".to_string(), Value::String(id)),
            ("type".to_string(), Value::String("function".to_string())),
            ("function".to_string(), Value::Object(function)),
        ])));
        self.index += 1;
        self.visible = false;
        self.start = None;
    }

    pub(super) fn settle(&mut self) {
        let Some(start) = self.rejected.take() else {
            return;
        };
        self.start = None;
        let text = self
            .text
            .get(start..self.consumed())
            .unwrap_or_default()
            .to_string();
        self.emit(text);
    }

    fn emit(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        let blank = python::strip(&text).is_empty();
        self.fragments.push(text);
        if !self.visible {
            if blank {
                return;
            }
            self.visible = true;
        }
        let unsent = self.fragments.get(self.sent..).unwrap_or_default().concat();
        self.sent = self.fragments.len();
        self.events.push(Event::Text(unsent));
    }
}
