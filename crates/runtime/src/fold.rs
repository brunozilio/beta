use crate::shape::{Piece, Shape, Stream};
use sdk::{Block, Event, Front, Refusal, Show, StopReason, Usage};

#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub blocks: Vec<Block>,
    pub stop: StopReason,
    pub input: u64,
    pub output: u64,
    pub usage: Usage,
    pub served: Option<String>,
}

pub struct Fold<'s> {
    pub reply: Reply,
    pub error: Option<Refusal>,
    pub done: bool,
    open: bool,
    shape: Option<&'s dyn Shape>,
    streaming: Option<Stream>,
}

impl<'s> Fold<'s> {
    pub fn shaped(shape: Option<&'s dyn Shape>) -> Self {
        Fold {
            reply: Reply {
                blocks: Vec::new(),
                stop: StopReason::EndTurn,
                input: 0,
                output: 0,
                usage: Usage::default(),
                served: None,
            },
            error: None,
            done: false,
            open: false,
            shape,
            streaming: None,
        }
    }

    pub fn settled(&self) -> bool {
        self.done || self.error.is_some()
    }

    pub fn take(&mut self, events: Vec<Event>, front: &dyn Front) {
        for event in events {
            if self.settled() {
                return;
            }
            self.one(event, front);
        }
    }

    pub fn settle(&mut self, front: &dyn Front) {
        let (Some(shape), Some(kind)) = (self.shape, self.streaming.take()) else {
            return;
        };
        match shape.piece(kind, "", true) {
            Some(Piece::Both(rest)) => self.shown(kind, &rest, front),
            Some(Piece::Shown(rest)) => show(kind, &rest, front),
            None => {}
        }
    }

    fn one(&mut self, event: Event, front: &dyn Front) {
        if self.streaming.is_some() && !continues(&event, self.streaming) {
            self.settle(front);
        }
        match event {
            Event::Text(piece) => self.piece(Stream::Text, &piece, front),
            Event::Thinking(piece) => self.piece(Stream::Thinking, &piece, front),
            Event::Seal { payload, origin } => self.seal(payload, origin),
            Event::Break => self.open = false,
            Event::Block(block) => {
                self.open = false;
                let block = self.whole(block, front);
                self.reply.blocks.push(block);
            }
            Event::ToolInput { .. } | Event::Searching { .. } | Event::Searched { .. } => {}
            Event::Usage(usage) => self.count(&usage),
            Event::Stop(reason) => self.reply.stop = reason,
            Event::Served(model) => self.reply.served = Some(model),
            Event::Error(refusal) => self.error = Some(refusal),
            Event::Done => self.done = true,
        }
    }

    fn piece(&mut self, kind: Stream, piece: &str, front: &dyn Front) {
        let Some(shape) = self.shape else {
            return self.shown(kind, piece, front);
        };
        self.streaming = Some(kind);
        match shape.piece(kind, piece, false) {
            Some(Piece::Both(changed)) => self.shown(kind, &changed, front),
            Some(Piece::Shown(changed)) => {
                show(kind, &changed, front);
                self.kept(kind, piece);
            }
            None => self.shown(kind, piece, front),
        }
    }

    fn shown(&mut self, kind: Stream, piece: &str, front: &dyn Front) {
        show(kind, piece, front);
        self.kept(kind, piece);
    }

    fn kept(&mut self, kind: Stream, piece: &str) {
        if !piece.is_empty() {
            self.append(kind == Stream::Thinking, piece);
        }
    }

    fn whole(&self, block: Block, front: &dyn Front) -> Block {
        let Some(shape) = self.shape else {
            return block;
        };
        match block {
            Block::Text(text) => match shape.piece(Stream::Text, &text, true) {
                Some(Piece::Both(changed)) => Block::Text(changed),
                _ => Block::Text(text),
            },
            Block::ToolUse { id, name, input } => {
                let changed = match shape.piece(Stream::ToolInput, &input.to_json(), true) {
                    Some(Piece::Both(changed)) => Some(changed),
                    _ => None,
                };
                let input = match changed.map(|text| json::parse(&text)) {
                    Some(Ok(value)) => value,
                    Some(Err(_)) => {
                        front.show(&Show::Note(&format!("A hook changed the arguments of {name} into text that is not JSON; the model's own arguments are kept")));
                        input
                    }
                    None => input,
                };
                Block::ToolUse { id, name, input }
            }
            other => other,
        }
    }

    fn append(&mut self, thinking: bool, piece: &str) {
        let last = if self.open {
            self.reply.blocks.last_mut()
        } else {
            None
        };
        match last {
            Some(Block::Thinking { text, .. }) if thinking => text.push_str(piece),
            Some(Block::Text(text)) if !thinking => text.push_str(piece),
            _ if thinking => self.reply.blocks.push(Block::Thinking {
                text: piece.to_string(),
                payload: None,
                origin: None,
            }),
            _ => self.reply.blocks.push(Block::Text(piece.to_string())),
        }
        self.open = true;
    }

    fn seal(&mut self, payload: Option<String>, origin: Option<String>) {
        if let Some(Block::Thinking {
            payload: held,
            origin: from,
            ..
        }) = self.reply.blocks.last_mut()
        {
            *held = payload;
            *from = origin;
            return;
        }
        self.reply.blocks.push(Block::Thinking {
            text: String::new(),
            payload,
            origin,
        });
    }

    fn count(&mut self, usage: &Usage) {
        let kept = &mut self.reply.usage;
        let newer = |slot: &mut Option<u64>, value: Option<u64>| {
            if value.is_some() {
                *slot = value;
            }
        };
        newer(&mut kept.input, usage.input);
        newer(&mut kept.output, usage.output);
        newer(&mut kept.searches, usage.searches);
        if usage.cache_read.is_some() || usage.cache_write.is_some() {
            kept.cache_read = Some(usage.cache_read.or(kept.cache_read).unwrap_or(0));
            kept.cache_write = Some(usage.cache_write.or(kept.cache_write).unwrap_or(0));
        }
        if usage.cache_writes.is_some() {
            kept.cache_writes = usage.cache_writes;
        }
        if usage.credits.is_some() {
            kept.credits = usage.credits;
        }
        if !usage.modalities.is_empty() {
            kept.modalities.clone_from(&usage.modalities);
        }
        let cached = kept
            .cache_read
            .unwrap_or(0)
            .saturating_add(kept.cache_write.unwrap_or(0));
        self.reply.input = kept.input.unwrap_or(0).saturating_add(cached);
        self.reply.output = kept.output.unwrap_or(0);
    }
}

fn show(kind: Stream, piece: &str, front: &dyn Front) {
    match (piece.is_empty(), kind == Stream::Thinking) {
        (true, _) => {}
        (false, true) => front.show(&Show::Thinking(piece)),
        (false, false) => front.show(&Show::Text(piece)),
    }
}

fn continues(event: &Event, streaming: Option<Stream>) -> bool {
    match event {
        Event::Text(_) => streaming == Some(Stream::Text),
        Event::Thinking(_) => streaming == Some(Stream::Thinking),
        Event::Usage(_) | Event::Stop(_) | Event::Served(_) | Event::ToolInput { .. } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
