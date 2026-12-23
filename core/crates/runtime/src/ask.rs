use crate::fold::{Fold, Reply};
use crate::frames::Framer;
use crate::held::held;
use crate::renewal::{Renewals, unkept};
use crate::shape::{Shape, sent};
use sdk::ports::Head;
use sdk::{
    Config, Credentials, Ctx, EncodeInput, Front, Kind, Model, Provider, Refusal, Refused, Request,
    Retry, Show, State, Turn,
};
use std::sync::Mutex;

const RETRIES: u32 = 3;
const LONGEST_WAIT: u64 = 30;
const REFUSED_BODY: usize = 64 * 1024;
const ENDED_EARLY: &str = "the answer stopped before it finished; send the message again";

pub struct Link<'a> {
    pub provider: &'a dyn Provider,
    pub credentials: &'a dyn Credentials,
    pub ctx: &'a Ctx<'a>,
    pub model: Option<&'a Model>,
    pub shape: Option<&'a dyn Shape>,
}

pub struct Answered {
    pub reply: Result<Reply, Refusal>,
    pub retries: Vec<Retry>,
}

struct Failure {
    refusal: Refusal,
    streamed: bool,
}

pub fn ask(link: &Link, config: &Mutex<Config>, turn: &Turn, front: &dyn Front) -> Answered {
    let mut copy = None;
    let turn = match sent(link.shape, turn, &mut copy) {
        Ok(turn) => turn,
        Err(reason) => return answered(Err(Refusal::from(reason)), Vec::new()),
    };
    let mut waits = 0;
    let mut renewals = Renewals::default();
    let mut retries = Vec::new();
    loop {
        let current = held(config).clone();
        let failure = match once(link, &current, turn, front) {
            Ok(reply) => return answered(Ok(reply), retries),
            Err(failure) => failure,
        };
        let refusal = failure.refusal;
        let at_ms = link.ctx.clock.now_ms();
        let again = match refusal.kind {
            Kind::Unauthorized if renewals.open() => {
                renew(link, (config, &current), &mut renewals, front)
            }
            Kind::Overloaded | Kind::Network if !failure.streamed && waits < RETRIES => {
                waits += 1;
                if !pause(link, &refusal, waits, front) {
                    return answered(Ok(Fold::shaped(None).reply), retries);
                }
                true
            }
            _ => false,
        };
        if !again {
            return answered(Err(refusal), retries);
        }
        retries.push(Retry {
            at_ms,
            kind: refusal.kind.as_str().to_string(),
            message: refusal.message,
        });
    }
}

fn answered(reply: Result<Reply, Refusal>, retries: Vec<Retry>) -> Answered {
    Answered { reply, retries }
}

fn pause(link: &Link, refusal: &Refusal, waits: u32, front: &dyn Front) -> bool {
    let seconds = refusal
        .retry_after_ms
        .map_or(1 << (waits - 1), |ms| ms.div_ceil(1000))
        .clamp(1, LONGEST_WAIT);
    front.show(&Show::Note(&format!(
        "{refusal}. Trying again in {seconds}s ({waits} of {RETRIES})."
    )));
    for _ in 0..seconds {
        if front.cancelled() {
            return false;
        }
        link.ctx.clock.sleep(1);
    }
    true
}

fn renew(
    link: &Link,
    (config, refused): (&Mutex<Config>, &Config),
    renewals: &mut Renewals,
    front: &dyn Front,
) -> bool {
    if refused.auth.is_none() {
        return false;
    }
    match renewals.renew((link.provider, link.credentials), link.ctx, refused) {
        Ok(renewal) => {
            if let Some(why) = &renewal.unkept {
                front.show(&Show::Note(&unkept(why)));
            }
            *held(config) = renewal.config;
            true
        }
        Err(why) => {
            front.show(&Show::Note(&format!(
                "The sign-in could not be renewed: {why}"
            )));
            false
        }
    }
}

fn base_of(link: &Link, config: &Config) -> String {
    if config.base_url.is_empty() {
        link.provider.base(link.ctx, config)
    } else {
        config.base_url.trim_end_matches('/').to_string()
    }
}

fn once(link: &Link, config: &Config, turn: &Turn, front: &dyn Front) -> Result<Reply, Failure> {
    let base = base_of(link, config);
    let input = EncodeInput {
        turn,
        model: link.model,
        config,
        base: &base,
    };
    let request = link.provider.encode(link.ctx, &input);
    let Request {
        url,
        headers,
        body,
        state,
        framing,
    } = request.map_err(|refusal| Failure {
        refusal,
        streamed: false,
    })?;
    let mut stream = Stream {
        provider: link.provider,
        state,
        framer: Framer::new(framing),
        fold: Fold::shaped(link.shape),
        refused: Vec::new(),
        broken: None,
    };
    let sent = link
        .ctx
        .http
        .stream(&url, &headers, &body.to_json(), &mut |head, bytes| {
            stream.chunk(head, bytes, front)
        });
    stream.close(sent, front)
}

struct Stream<'a> {
    provider: &'a dyn Provider,
    state: State,
    framer: Framer,
    fold: Fold<'a>,
    refused: Vec<u8>,
    broken: Option<String>,
}

impl Stream<'_> {
    fn chunk(&mut self, head: &Head, bytes: &[u8], front: &dyn Front) -> bool {
        if front.cancelled() {
            return false;
        }
        if head.status >= 400 {
            let room = REFUSED_BODY.saturating_sub(self.refused.len());
            self.refused.extend(bytes.iter().take(room));
            return true;
        }
        let frames = self.framer.push(bytes);
        self.feed(frames, false, front);
        self.broken.is_none() && !self.fold.settled()
    }

    fn feed(&mut self, frames: Result<Vec<sdk::Frame>, String>, end: bool, front: &dyn Front) {
        let events = frames.and_then(|frames| self.provider.frame(&mut self.state, &frames, end));
        match events {
            Ok(events) => self.fold.take(events, front),
            Err(error) => self.broken = Some(error),
        }
    }

    fn close(mut self, sent: Result<Head, String>, front: &dyn Front) -> Result<Reply, Failure> {
        let streamed = !self.fold.reply.blocks.is_empty();
        let failed = |refusal| Failure { refusal, streamed };
        if front.cancelled() {
            self.fold.settle(front);
            return Ok(self.fold.reply);
        }
        let head = sent.map_err(|error| failed(Refusal::new(Kind::Network, error)))?;
        if head.status >= 400 {
            let body = String::from_utf8_lossy(&self.refused);
            let refused = Refused {
                status: head.status,
                headers: &head.headers,
                body: &body,
            };
            return Err(failed(self.provider.classify(&refused)));
        }
        if self.broken.is_none() && !self.fold.settled() {
            let rest = self.framer.finish();
            self.feed(rest, true, front);
        }
        self.fold.settle(front);
        if let Some(error) = self.broken {
            return Err(failed(Refusal::new(Kind::Network, error)));
        }
        if let Some(refusal) = self.fold.error {
            return Err(failed(refusal));
        }
        if !self.fold.done {
            return Err(failed(Refusal::new(Kind::Network, ENDED_EARLY)));
        }
        Ok(self.fold.reply)
    }
}

#[cfg(test)]
mod tests;
