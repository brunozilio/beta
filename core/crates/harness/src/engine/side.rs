use super::{Engine, Part, Place};
use runtime::{Reply, ask};
use sdk::spend::Call;
use sdk::{Block, Front, Message, Refusal, Turn};

pub(super) fn said(blocks: &[Block]) -> String {
    let texts = blocks.iter().filter_map(|block| match block {
        Block::Text(text) => Some(text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join("\n")
}

impl Engine<'_> {
    pub(super) fn shared(
        &self,
        messages: &[Message],
        label: &str,
        front: &dyn Front,
        place: &Place,
    ) -> Result<(Turn, Reply, Call), Refusal> {
        let main = self.parts.agents[0].as_ref();
        self.with_job(
            main,
            front,
            (Part::Main, super::MAIN),
            place,
            |job, account| {
                let turn = job.turn(messages);
                let called = self.called((label, account), &turn, || {
                    ask(&job.link, &account.config, &turn, front)
                });
                called.map(|(reply, call)| (turn, reply, call))
            },
        )?
    }
}
