mod canonical;
mod marks;
mod read;
mod values;

use super::python::{self, Style};
use json::Value;
use marks::{Marker, unmark};
use values::{STRING, Tools, Types};

const CALL_OPEN: &str = "<tool_call>\n<function=";
const THINK_CLOSE: &str = "</think>";
const CALL_CLOSE: &str = "</tool_call>";
const KEY_OPEN: &str = "<parameter=";
const VALUE_CLOSE: &str = "\n</parameter>\n";
const ARGUMENT_TAGS: [&str; 3] = [KEY_OPEN, "</function>", CALL_CLOSE];
const VALUE_ENDS: [&str; 3] = [
    "\n</parameter>\n<parameter=",
    "\n</parameter>\n</function>",
    "\n</parameter>\n</tool_call>",
];
const NAME_SPACE: [char; 4] = [' ', '\t', '\n', '\r'];
const LONGEST_NAME: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Text(String),
    Call(Value),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Content,
    Name,
    Arguments,
    Parameter,
    Value,
    Closing,
}

#[derive(Default)]
struct Open {
    name: String,
    fragments: Vec<String>,
    count: usize,
    seen: Vec<String>,
    parameters: Vec<(String, Types)>,
    other: Types,
    parameter: Option<String>,
    types: Types,
    streams: bool,
    started: bool,
    parts: Vec<String>,
}

impl Open {
    fn key(&mut self, name: &str) -> String {
        let separator = if self.count > 0 { "," } else { "" };
        self.count += 1;
        format!("{separator}{}:", python::quoted(name, Style::Compact))
    }

    fn begin(&mut self, name: &str) {
        let name = name.trim_matches(NAME_SPACE).to_string();
        let kept = !name.is_empty() && !self.seen.contains(&name);
        self.seen.push(name.clone());
        let declared = self.parameters.iter().find(|(known, _)| *known == name);
        self.types = declared.map_or(self.other, |(_, types)| *types);
        self.streams = self.types.is_none_or(|types| types == 0 || types == STRING);
        self.started = false;
        self.parts.clear();
        if self.streams && kept {
            let key = self.key(&name);
            self.fragments.push(format!("{key}\""));
        }
        self.parameter = kept.then_some(name);
    }

    fn put(&mut self, text: &str) {
        if self.parameter.is_none() {
            return;
        }
        let mut text = text;
        if !self.started {
            if text.is_empty() {
                return;
            }
            self.started = true;
            text = text.strip_prefix('\n').unwrap_or(text);
        }
        if text.is_empty() {
            return;
        }
        if self.streams {
            let quoted = python::quoted(text, Style::Compact);
            let inner = quoted.get(1..quoted.len() - 1).unwrap_or_default();
            self.fragments.push(inner.to_string());
        } else {
            self.parts.push(text.to_string());
        }
    }

    fn end(&mut self, text: &str) {
        if let Some(name) = self.parameter.clone() {
            let mut text = text;
            if !self.started {
                self.started = true;
                text = text.strip_prefix('\n').unwrap_or(text);
            }
            self.put(text);
            if self.streams {
                self.fragments.push("\"".to_string());
            } else {
                let value = values::converted(&self.parts.concat(), self.types.unwrap_or(0));
                let key = self.key(&name);
                self.fragments.push(format!("{key}{value}"));
            }
        }
        self.parameter = None;
        self.parts.clear();
    }
}

fn next_tag<'a>(text: &str, tags: &[&'a str]) -> Option<(usize, &'a str)> {
    let found = tags
        .iter()
        .filter_map(|tag| text.find(tag).map(|at| (at, *tag)));
    found.min()
}

fn call_name(name: &str) -> Option<String> {
    let name = name.trim_matches(NAME_SPACE);
    let count = name.chars().count();
    let clean = !name.contains(['<', '>', '\n', '\r']);
    (count > 0 && count <= LONGEST_NAME && clean).then(|| name.to_string())
}

pub struct Reply {
    tools: Option<Tools>,
    marker: Marker,
    prefix: String,
    text: String,
    pending: String,
    state: State,
    open: Option<Open>,
    start: Option<usize>,
    rejected: Option<usize>,
    fragments: Vec<String>,
    sent: usize,
    visible: bool,
    index: usize,
    events: Vec<Event>,
}

impl Reply {
    pub fn new(request: &Value, prefix: &str) -> Result<Self, String> {
        let tools = super::tools(request.get("tools"))?;
        Ok(Reply {
            visible: tools.is_empty(),
            tools: (!tools.is_empty()).then(|| Tools::new(&tools)),
            marker: Marker::default(),
            prefix: prefix.to_string(),
            text: String::new(),
            pending: String::new(),
            state: State::Content,
            open: None,
            start: None,
            rejected: None,
            fragments: Vec::new(),
            sent: 0,
            index: 0,
            events: Vec::new(),
        })
    }

    pub fn put(&mut self, text: &str, tag: bool) -> Vec<Event> {
        let marked = self.marker.put(text, tag);
        self.read(&marked);
        self.drain()
    }

    pub fn finish(&mut self, cut: bool) -> Vec<Event> {
        let rest = self.marker.flush();
        self.read(&rest);
        let open = matches!(
            self.state,
            State::Name | State::Arguments | State::Parameter | State::Value
        );
        let dropped = cut && open;
        if dropped {
            self.pending.clear();
            self.state = State::Content;
            self.open = None;
            self.start = None;
        }
        if !cut {
            self.close_open();
        }
        if self.state == State::Closing {
            self.pending.clear();
            self.state = State::Content;
        }
        self.settle();
        self.last_text(cut, dropped);
        self.drain()
    }

    fn last_text(&mut self, cut: bool, dropped: bool) {
        let partial = cut && self.tags().iter().any(|tag| tag.starts_with(&self.pending));
        let pending = std::mem::take(&mut self.pending);
        let called = self.index > 0 || dropped;
        if self.state == State::Content && !pending.is_empty() && !partial {
            self.fragments.push(pending);
        } else if called {
            self.fragments.truncate(self.sent);
        }
        let streamed = self.fragments.get(..self.sent).unwrap_or_default().concat();
        let content = if called && cut {
            streamed.clone()
        } else {
            self.fragments.concat()
        };
        if let Some(unsent) = content
            .get(streamed.len()..)
            .filter(|rest| !rest.is_empty())
        {
            self.events.push(Event::Text(unsent.to_string()));
        }
    }

    fn close_open(&mut self) {
        if self.state == State::Name {
            let name = std::mem::take(&mut self.pending);
            self.begin_call(&name);
        }
        if self.state == State::Value {
            self.pending.clear();
            self.end_parameter("");
        }
        if matches!(self.state, State::Arguments | State::Parameter) {
            self.pending.clear();
            self.finish_call();
        }
    }

    fn drain(&mut self) -> Vec<Event> {
        let events = std::mem::take(&mut self.events).into_iter();
        let unmarked = events.map(|event| match event {
            Event::Text(text) => Event::Text(unmark(&text)),
            call => call,
        });
        unmarked
            .filter(|event| *event != Event::Text(String::new()))
            .collect()
    }

    fn tags(&self) -> &'static [&'static str] {
        if self.tools.is_some() {
            &[CALL_OPEN, THINK_CLOSE]
        } else {
            &[THINK_CLOSE]
        }
    }
}

#[cfg(test)]
mod tests;
