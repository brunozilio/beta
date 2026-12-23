use super::choosing::Named;
use super::{Engine, Inner, Place, Seat, side};
use crate::dispatch::Started;
use runtime::{Link, Reply, Shape, ask};
use sdk::hook::{Llm, Prefix};
use sdk::spend::Call;
use sdk::{Cache, Intent, Message, Refusal, Turn};

pub(super) struct Bare<'b> {
    pub(super) label: &'b str,
    pub(super) effort: &'b str,
    pub(super) system: &'b str,
    pub(super) started: &'b Started,
}

impl Engine<'_> {
    pub(super) fn bare(
        &self,
        named: &Named,
        bare: &Bare,
        messages: Vec<Message>,
    ) -> Result<(Turn, Reply, Call), Refusal> {
        let account = named.account.as_ref();
        let model = named.model.as_ref();
        let ctx = super::ctx(self.host, &account.settings);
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
            provider: account.provider(),
            credentials: self.parts.found(account.id())?.credentials.as_ref(),
            ctx: &ctx,
            model,
            shape: shaping.as_ref().map(|shaping| shaping as &dyn Shape),
        };
        let turn = Turn {
            model: named.id.clone(),
            system: bare.system.to_string(),
            messages,
            tools: Vec::new(),
            effort: bare.effort.to_string(),
            max_tokens: Self::output_limit(account, model)?,
            intent: Some(Intent {
                cache: Some(Cache::None),
                key: None,
            }),
            conversation: String::new(),
        };
        let quiet = Inner::new(self.host.front, bare.label);
        let (reply, call) = self.called((bare.label, account), &turn, || {
            ask(&link, &account.config, &turn, &quiet)
        })?;
        Ok((turn, reply, call))
    }

    pub(crate) fn consult(
        &self,
        seat: &Seat,
        started: &Started,
        request: Llm,
    ) -> Result<String, Refusal> {
        let (turn, reply, call) = match request.prefix {
            Prefix::Main => {
                let place = Place {
                    started_by: started.to_vec(),
                    ..Place::default()
                };
                let quiet = Inner::new(seat.front, request.label);
                let front = match request.shown {
                    true => seat.front,
                    false => &quiet,
                };
                self.shared(&request.messages, request.label, front, &place)?
            }
            Prefix::None => {
                let named = self.named(request.model).unwrap_or_else(|_| self.main());
                let effort = request.effort.map(str::to_string).or(named.effort.clone());
                let bare = Bare {
                    label: request.label,
                    effort: effort.as_deref().unwrap_or(self.effort),
                    system: request.system.unwrap_or_default(),
                    started,
                };
                self.bare(&named, &bare, request.messages)?
            }
        };
        let by_hook = Seat {
            thread: request.label,
            main: false,
            started,
            ..*seat
        };
        self.answered(&by_hook, (request.label, &turn, &reply), &call);
        Ok(side::said(&reply.blocks))
    }
}
