use super::{Fold, Wire, frame_with};
use json::Value;
use sdk::{Block, Event, Frame, Image, Message, Refusal, Role, State, StopReason, ToolSpec, Turn};

pub const PIXEL: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+a6wAAAABJRU5ErkJggg==";

pub fn fixture(name: &str) -> &'static str {
    match name {
        "chat_reasoning_tool_call.sse" => {
            include_str!("../../../tests/fixtures/ai_providers/chat_reasoning_tool_call.sse")
        }
        "chat_tool_use.sse" => {
            include_str!("../../../tests/fixtures/ai_providers/chat_tool_use.sse")
        }
        "messages_tool_use.sse" => {
            include_str!("../../../tests/fixtures/ai_providers/messages_tool_use.sse")
        }
        _ => include_str!("../../../tests/fixtures/ai_providers/responses_tool_use.sse"),
    }
}

pub fn binary_fixture(name: &str) -> &'static [u8] {
    match name {
        "text.bin" => include_bytes!("../../../tests/fixtures/ai_providers/text.bin"),
        _ => include_bytes!("../../../tests/fixtures/ai_providers/tool_use.bin"),
    }
}

pub fn sse_frames(text: &str) -> Vec<Frame> {
    let mut frames = Vec::new();
    let (mut event, mut data): (String, Vec<String>) = (String::new(), Vec::new());
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.is_empty() {
            if !data.is_empty() {
                frames.push(Frame::Sse {
                    event: std::mem::take(&mut event),
                    data: data.join("\n"),
                });
                data.clear();
            }
            event.clear();
        } else if !line.starts_with(':') {
            let (field, value) = line.split_once(':').unwrap_or((line, ""));
            let value = value.strip_prefix(' ').unwrap_or(value);
            match field {
                "event" => event = value.to_string(),
                "data" => data.push(value.to_string()),
                _ => {}
            }
        }
    }
    if !data.is_empty() {
        frames.push(Frame::Sse {
            event,
            data: data.join("\n"),
        });
    }
    frames
}

pub fn datas(lines: &[&str]) -> Vec<Frame> {
    lines
        .iter()
        .map(|data| Frame::Sse {
            event: String::new(),
            data: (*data).to_string(),
        })
        .collect()
}

fn header_pairs(bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let name_length = usize::from(bytes[at]);
        let name = String::from_utf8_lossy(&bytes[at + 1..at + 1 + name_length]).to_string();
        at += 1 + name_length;
        let kind = bytes[at];
        at += 1;
        match kind {
            6 | 7 => {
                let length = usize::from(bytes[at]) << 8 | usize::from(bytes[at + 1]);
                if kind == 7 {
                    let value =
                        String::from_utf8_lossy(&bytes[at + 2..at + 2 + length]).to_string();
                    out.push((name, value));
                }
                at += 2 + length;
            }
            0 | 1 => {}
            2 => at += 1,
            3 => at += 2,
            4 => at += 4,
            5 | 8 => at += 8,
            9 => at += 16,
            _ => return Err("invalid event stream header".to_string()),
        }
    }
    Ok(out)
}

pub fn binary_frames(bytes: &[u8]) -> Result<Vec<Frame>, String> {
    let mut frames = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes.len() - at < 12 {
            return Err("the event stream was cut short".to_string());
        }
        let word = |from: usize| {
            u32::from_be_bytes([
                bytes[from],
                bytes[from + 1],
                bytes[from + 2],
                bytes[from + 3],
            ]) as usize
        };
        let (total, head) = (word(at), word(at + 4));
        if total > 16 << 20 || total < 16 + head {
            return Err(format!("invalid event stream message length {total}"));
        }
        if at + total > bytes.len() {
            return Err("the event stream was cut short".to_string());
        }
        let headers = header_pairs(&bytes[at + 12..at + 12 + head])?;
        let payload = String::from_utf8_lossy(&bytes[at + 12 + head..at + total - 4]).to_string();
        frames.push(Frame::Binary { headers, payload });
        at += total;
    }
    Ok(frames)
}

pub fn binary_frame(headers: &[(&str, &str)], payload: &str) -> Vec<u8> {
    let mut head = Vec::new();
    for (name, value) in headers {
        head.push(name.len() as u8);
        head.extend(name.bytes());
        head.push(7);
        head.extend((value.len() as u16).to_be_bytes());
        head.extend(value.bytes());
    }
    let total = 12 + head.len() + payload.len() + 4;
    let mut out = (total as u32).to_be_bytes().to_vec();
    out.extend((head.len() as u32).to_be_bytes());
    out.extend([0; 4]);
    out.extend(head);
    out.extend(payload.bytes());
    out.extend([0; 4]);
    out
}

#[derive(Debug, Clone, PartialEq)]
pub enum Delta {
    Thinking(String),
    Text(String),
    ToolInput(String, String),
    Searching(String, String),
    Searched(String, String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Counted {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub searches: u64,
    pub credits: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Folded {
    pub blocks: Vec<Block>,
    pub stop: StopReason,
    pub usage: Counted,
    pub served: Option<String>,
    pub deltas: Vec<Delta>,
    pub error: Option<Refusal>,
    pub done: bool,
}

impl Default for Folded {
    fn default() -> Self {
        Folded::new()
    }
}

impl Folded {
    pub fn new() -> Self {
        Folded {
            blocks: Vec::new(),
            stop: StopReason::EndTurn,
            usage: Counted::default(),
            served: None,
            deltas: Vec::new(),
            error: None,
            done: false,
        }
    }

    pub fn said(&self, thinking: bool) -> String {
        self.deltas
            .iter()
            .filter_map(|delta| match delta {
                Delta::Thinking(piece) if thinking => Some(piece.as_str()),
                Delta::Text(piece) if !thinking => Some(piece.as_str()),
                _ => None,
            })
            .collect()
    }

    pub fn kind(&self, thinking: bool) -> String {
        self.blocks
            .iter()
            .filter_map(|block| match block {
                Block::Thinking { text, .. } if thinking => Some(text.as_str()),
                Block::Text(text) if !thinking => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }
}

fn append(folded: &mut Folded, thinking: bool, piece: &str, open: &mut bool) {
    let extended = match (folded.blocks.last_mut(), *open) {
        (Some(Block::Thinking { text, .. }), true) if thinking => Some(text),
        (Some(Block::Text(text)), true) if !thinking => Some(text),
        _ => None,
    };
    match extended {
        Some(text) => text.push_str(piece),
        None if thinking => folded.blocks.push(thought(piece, None, None)),
        None => folded.blocks.push(Block::Text(piece.to_string())),
    }
    *open = true;
    let delta = if thinking {
        Delta::Thinking(piece.to_string())
    } else {
        Delta::Text(piece.to_string())
    };
    folded.deltas.push(delta);
}

fn sealed(folded: &mut Folded, payload: &Option<String>, origin: &Option<String>) {
    if let Some(Block::Thinking {
        payload: held,
        origin: from,
        ..
    }) = folded.blocks.last_mut()
    {
        *held = payload.clone();
        *from = origin.clone();
    } else {
        folded.blocks.push(Block::Thinking {
            text: String::new(),
            payload: payload.clone(),
            origin: origin.clone(),
        });
    }
}

fn counted(folded: &mut Folded, usage: &sdk::Usage) {
    let set = |slot: &mut u64, value: Option<u64>| {
        if let Some(value) = value {
            *slot = value;
        }
    };
    set(&mut folded.usage.input, usage.input);
    set(&mut folded.usage.output, usage.output);
    set(&mut folded.usage.cache_read, usage.cache_read);
    set(&mut folded.usage.cache_write, usage.cache_write);
    set(&mut folded.usage.searches, usage.searches);
    if usage.credits.is_some() {
        folded.usage.credits = usage.credits;
    }
}

pub fn fold(events: Vec<Event>, folded: &mut Folded, open: &mut bool) {
    for event in events {
        if folded.done || folded.error.is_some() {
            return;
        }
        match event {
            Event::Text(piece) => append(folded, false, &piece, open),
            Event::Thinking(piece) => append(folded, true, &piece, open),
            Event::Seal { payload, origin } => sealed(folded, &payload, &origin),
            Event::Break => *open = false,
            Event::Block(block) => {
                *open = false;
                folded.blocks.push(block);
            }
            Event::ToolInput { name, piece } => folded.deltas.push(Delta::ToolInput(name, piece)),
            Event::Searching { id, query } => folded.deltas.push(Delta::Searching(id, query)),
            Event::Searched { id, found } => folded.deltas.push(Delta::Searched(id, found)),
            Event::Usage(usage) => counted(folded, &usage),
            Event::Stop(reason) => folded.stop = reason,
            Event::Served(model) => folded.served = Some(model),
            Event::Error(refusal) => folded.error = Some(refusal),
            Event::Done => folded.done = true,
        }
    }
}

pub fn streamed(mut state: State, frames: &[Frame], batch: usize) -> Folded {
    let mut folded = Folded::new();
    let mut open = false;
    let size = batch.clamp(1, frames.len().max(1));
    for chunk in frames.chunks(size) {
        if folded.done || folded.error.is_some() {
            break;
        }
        let events = frame_with(&mut state, chunk, false).unwrap_or_default();
        fold(events, &mut folded, &mut open);
    }
    if !folded.done && folded.error.is_none() {
        let events = frame_with(&mut state, &[], true).unwrap_or_default();
        fold(events, &mut folded, &mut open);
    }
    if !folded.done && folded.error.is_none() {
        folded.error = Some(Refusal::new(
            sdk::Kind::Network,
            "the stream ended before the turn finished",
        ));
    }
    folded
}

pub fn run(wire: Wire, frames: &[Frame]) -> Folded {
    streamed(
        State::new(Fold::new(wire, None, "seed".to_string())),
        frames,
        usize::MAX,
    )
}

pub fn both(wire: Wire, frames: &[Frame]) -> Folded {
    let whole = run(wire, frames);
    let single = streamed(
        State::new(Fold::new(wire, None, "seed".to_string())),
        frames,
        1,
    );
    assert_eq!(single, whole);
    whole
}

pub fn turn() -> Turn {
    Turn {
        model: "model-1".to_string(),
        system: "Help the user.".to_string(),
        messages: vec![user(vec![text("hello")])],
        tools: Vec::new(),
        effort: "medium".to_string(),
        max_tokens: 64_000,
        intent: Some(sdk::Intent {
            cache: Some(sdk::Cache::Short),
            key: Some("conversation-1".to_string()),
        }),
        conversation: "00000000-0000-4000-8000-000000000001".to_string(),
    }
}

pub fn user(blocks: Vec<Block>) -> Message {
    Message {
        role: Role::User,
        blocks,
    }
}

pub fn assistant(blocks: Vec<Block>) -> Message {
    Message {
        role: Role::Assistant,
        blocks,
    }
}

pub fn text(value: &str) -> Block {
    Block::Text(value.to_string())
}

pub fn call(id: &str, name: &str, input: &str) -> Block {
    Block::ToolUse {
        id: id.to_string(),
        name: name.to_string(),
        input: json::parse(input).unwrap_or(Value::Null),
    }
}

pub fn result(id: &str, content: &str, is_error: bool) -> Block {
    Block::ToolResult {
        id: id.to_string(),
        content: content.to_string(),
        is_error,
        images: None,
    }
}

pub fn shot(id: &str, content: &str) -> Block {
    let images = Some(vec![Image {
        media_type: "image/png".to_string(),
        data: PIXEL.to_string(),
    }]);
    Block::ToolResult {
        id: id.to_string(),
        content: content.to_string(),
        is_error: false,
        images,
    }
}

pub fn thought(value: &str, payload: Option<&str>, origin: Option<&str>) -> Block {
    Block::Thinking {
        text: value.to_string(),
        payload: payload.map(str::to_string),
        origin: origin.map(str::to_string),
    }
}

pub fn read_tool() -> ToolSpec {
    ToolSpec {
        name: "Read".to_string(),
        description: "Reads".to_string(),
        schema: json::parse(r#"{"type":"object"}"#).unwrap_or(Value::Null),
    }
}
