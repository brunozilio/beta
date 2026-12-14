use crate::fold::{Fold, Reply};
use crate::frames::Framer;
use crate::held::held;
use crate::shape::{Shape, sent};
use crate::veiled::{self, Revealing};
use sdk::ports::Head;
use sdk::{
    Config, Ctx, EncodeInput, Front, Kind, Model, Provider, Refusal, Refused, Request, Retry, Show,
    State, TokenAnswer, Tokens, Turn, Veil,
};
use std::sync::Mutex;

const RETRIES: u32 = 3;
const LONGEST_WAIT: u64 = 30;
const REFUSED_BODY: usize = 64 * 1024;
const NO_RENEWAL: &str = "this sign-in cannot be renewed; sign in again";
const ENDED_EARLY: &str = "the answer stopped before it finished; send the message again";

pub struct Link<'a> {
    pub provider: &'a dyn Provider,
    pub ctx: &'a Ctx<'a>,
    pub model: Option<&'a Model>,
    pub veil: Option<&'a dyn Veil>,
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
    let Some(veil) = link.veil else {
        return asked(link, config, turn, front);
    };
    let revealing = Revealing::new(front, veil);
    let mut answered = asked(link, config, &veiled::hide(veil, turn), &revealing);
    revealing.flush();
    answered.reply = answered.reply.map(|mut reply| {
        reply.blocks = veiled::reveal(veil, reply.blocks);
        reply
    });
    answered
}

fn asked(link: &Link, config: &Mutex<Config>, turn: &Turn, front: &dyn Front) -> Answered {
    let mut copy = None;
    let turn = match sent(link.shape, turn, &mut copy) {
        Ok(turn) => turn,
        Err(reason) => return answered(Err(Refusal::from(reason)), Vec::new()),
    };
    let mut waits = 0;
    let mut renewed = false;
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
            Kind::Unauthorized if !renewed => {
                renewed = true;
                renew(link, config).is_ok()
            }
            Kind::Overloaded | Kind::Network if !failure.streamed && waits < RETRIES => {
                waits += 1;
                pause(link, &refusal, waits, front)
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

fn renew(link: &Link, config: &Mutex<Config>) -> Result<(), String> {
    let previous = held(config).auth.clone().ok_or(NO_RENEWAL)?;
    let tokens = renewed(link.provider, link.ctx, &previous)?;
    held(config).auth = Some(tokens);
    Ok(())
}

pub fn renewed(provider: &dyn Provider, ctx: &Ctx, previous: &Tokens) -> Result<Tokens, String> {
    let session = provider.session().ok_or(NO_RENEWAL)?;
    let form = session.refresh(ctx, previous).ok_or(NO_RENEWAL)?;
    let mut headers = vec![("content-type".to_string(), form.content_type.to_string())];
    headers.extend(form.headers.iter().cloned());
    let reply = ctx.http.post(&form.url, &headers, &form.body)?;
    let answer = TokenAnswer {
        status: reply.status,
        body: &reply.body,
        previous: Some(previous),
        now_ms: ctx.clock.now_ms(),
    };
    session.tokens(ctx, &answer)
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
