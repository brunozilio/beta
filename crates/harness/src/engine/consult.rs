use super::{Engine, Inner, Place, Seat, side};
use crate::dispatch::Started;
use runtime::{Link, Reply, Shape, ask};
use sdk::hook::{Llm, Prefix};
use sdk::{Cache, Intent, Message, Model, Refusal, Role, Turn};

pub(super) struct Bare<'b> {
    pub(super) label: &'b str,
    pub(super) effort: &'b str,
    pub(super) system: &'b str,
    pub(super) started: &'b Started,
}

impl Engine<'_> {
    pub(super) fn bare(
        &self,
        (model, model_id): (Option<&Model>, &str),
        bare: &Bare,
        messages: Vec<Message>,
    ) -> Result<(Turn, Reply), Refusal> {
        let ctx = super::ctx(self.host, &self.settings);
        let seat = Seat {
            thread: bare.label,
            main: false,
            front: self.host.front,
            started: bare.started,
            messages: &[],
            root: &self.host.root,
        };
        let shaping = self.shaping(seat);
        let link = Link {
            provider: self.provider,
            ctx: &ctx,
            model,
            veil: self.parts.veil.as_deref(),
            shape: shaping.as_ref().map(|shaping| shaping as &dyn Shape),
        };
        let turn = Turn {
            model: model_id.to_string(),
            system: bare.system.to_string(),
            messages,
            tools: Vec::new(),
            effort: bare.effort.to_string(),
            max_tokens: self.output_limit(model)?,
            intent: Some(Intent {
                cache: Some(Cache::None),
                key: None,
            }),
            conversation: String::new(),
        };
        let quiet = Inner::new(self.host.front, bare.label);
        let reply = self.called(bare.label, &turn, || {
            ask(&link, &self.config, &turn, &quiet)
        })?;
        Ok((turn, reply))
    }

    fn picked<'p>(&'p self, model: Option<&'p str>) -> (Option<&'p Model>, &'p str) {
        let provider = self.provider.info().id;
        let full = model.and_then(|id| self.chosen(provider, id));
        full.unwrap_or_else(|| self.model_for(model))
    }

    pub(super) fn consult(
        &self,
        seat: &Seat,
        started: &Started,
        request: Llm,
    ) -> Result<String, Refusal> {
        let (turn, reply) = match request.prefix {
            Prefix::Main => {
                let messages = prefixed(seat.messages, request.messages);
                let place = Place {
                    started_by: started.to_vec(),
                    ..Place::default()
                };
                let quiet = Inner::new(seat.front, request.label);
                self.shared(&messages, request.label, &quiet, &place)?
            }
            Prefix::None => {
                let tier = request.model.filter(|model| !model.contains(':'));
                let bare = Bare {
                    label: request.label,
                    effort: request
                        .effort
                        .unwrap_or_else(|| self.effort_for(tier, None)),
                    system: request.system.unwrap_or_default(),
                    started,
                };
                self.bare(self.picked(request.model), &bare, request.messages)?
            }
        };
        let by_hook = Seat {
            thread: request.label,
            main: false,
            started,
            ..*seat
        };
        self.answered(&by_hook, request.label, &turn, &reply);
        Ok(side::said(&reply.blocks))
    }
}

fn prefixed(conversation: &[Message], more: Vec<Message>) -> Vec<Message> {
    let mut messages = conversation.to_vec();
    for message in more {
        match messages.last_mut() {
            Some(last) if last.role == Role::User && message.role == Role::User => {
                last.blocks.extend(message.blocks);
            }
            _ => messages.push(message),
        }
    }
    messages
}
