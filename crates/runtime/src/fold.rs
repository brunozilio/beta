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

pub struct Fold {
    pub reply: Reply,
    pub error: Option<Refusal>,
    pub done: bool,
    open: bool,
}

impl Fold {
    pub fn new() -> Self {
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

    fn one(&mut self, event: Event, front: &dyn Front) {
        match event {
            Event::Text(piece) => {
                front.show(&Show::Text(&piece));
                self.append(false, &piece);
            }
            Event::Thinking(piece) => {
                front.show(&Show::Thinking(&piece));
                self.append(true, &piece);
            }
            Event::Seal { payload, origin } => self.seal(payload, origin),
            Event::Break => self.open = false,
            Event::Block(block) => {
                self.open = false;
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
            kept.cache_read = Some(usage.cache_read.unwrap_or(0));
            kept.cache_write = Some(usage.cache_write.unwrap_or(0));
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
        let cached = kept.cache_read.unwrap_or(0) + kept.cache_write.unwrap_or(0);
        self.reply.input = kept.input.unwrap_or(0) + cached;
        self.reply.output = kept.output.unwrap_or(0);
    }
}

#[cfg(test)]
mod tests {
    use super::Fold;
    use sdk::{Block, Event, Kind, Refusal, StopReason, Usage};
    use testkit::Screen;

    fn text(piece: &str) -> Event {
        Event::Text(piece.to_string())
    }

    #[test]
    fn pieces_join_into_one_block_until_a_break() {
        let screen = Screen::default();
        let mut fold = Fold::new();
        fold.take(
            vec![text("Hel"), text("lo"), Event::Break, text("Bye")],
            &screen,
        );
        assert_eq!(
            fold.reply.blocks,
            vec![
                Block::Text("Hello".to_string()),
                Block::Text("Bye".to_string())
            ]
        );
        assert_eq!(screen.said(), "HelloBye");
    }

    #[test]
    fn a_seal_signs_the_thinking_block_before_it() {
        let screen = Screen::default();
        let mut fold = Fold::new();
        let seal = Event::Seal {
            payload: Some("sig".to_string()),
            origin: None,
        };
        fold.take(vec![Event::Thinking("hm".to_string()), seal], &screen);
        assert_eq!(
            fold.reply.blocks,
            vec![Block::Thinking {
                text: "hm".to_string(),
                payload: Some("sig".to_string()),
                origin: None,
            }]
        );
    }

    #[test]
    fn usage_adds_cached_tokens_to_the_input_and_keeps_the_last_report() {
        let screen = Screen::default();
        let mut fold = Fold::new();
        let first = Usage {
            input: Some(10),
            cache_read: Some(90),
            ..Usage::default()
        };
        let last = Usage {
            output: Some(7),
            ..Usage::default()
        };
        fold.take(vec![Event::Usage(first), Event::Usage(last)], &screen);
        assert_eq!((fold.reply.input, fold.reply.output), (100, 7));
        let kept = &fold.reply.usage;
        assert_eq!((kept.cache_read, kept.cache_write), (Some(90), Some(0)));
        assert_eq!(kept.credits, None);
    }

    #[test]
    fn the_usage_of_a_call_keeps_every_field_last_reported_with_its_credits() {
        let screen = Screen::default();
        let mut fold = Fold::new();
        let metered = Usage {
            input: Some(40),
            output: Some(5),
            credits: Some(0.25),
            ..Usage::default()
        };
        fold.take(vec![Event::Usage(metered.clone())], &screen);
        assert_eq!(fold.reply.usage, metered);
        assert_eq!(fold.reply.input, 40);
    }

    #[test]
    fn nothing_is_taken_after_the_end_or_an_error() {
        let screen = Screen::default();
        let mut fold = Fold::new();
        let stop = Event::Stop(StopReason::ToolUse);
        fold.take(vec![stop, Event::Done, text("late")], &screen);
        assert!(fold.done && fold.reply.blocks.is_empty());
        assert_eq!(fold.reply.stop, StopReason::ToolUse);

        let mut failed = Fold::new();
        let error = Event::Error(Refusal::new(Kind::Overloaded, "busy"));
        failed.take(vec![error, text("late")], &screen);
        assert!(failed.settled() && failed.reply.blocks.is_empty());
    }
}
