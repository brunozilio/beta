use crate::fold::{Fold, Reply};
use crate::frames::Framer;
use crate::held::held;
use crate::veiled::{self, Revealing};
use sdk::ports::Head;
use sdk::{
    Config, Ctx, EncodeInput, Front, Kind, Model, Provider, Refusal, Refused, Request, Show, State,
    TokenAnswer, Tokens, Turn, Veil,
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
}

struct Failure {
    refusal: Refusal,
    streamed: bool,
}

pub fn ask(
    link: &Link,
    config: &Mutex<Config>,
    turn: &Turn,
    front: &dyn Front,
) -> Result<Reply, Refusal> {
    let Some(veil) = link.veil else {
        return asked(link, config, turn, front);
    };
    let revealing = Revealing::new(front, veil);
    let replied = asked(link, config, &veiled::hide(veil, turn), &revealing);
    revealing.flush();
    let mut reply = replied?;
    reply.blocks = veiled::reveal(veil, reply.blocks);
    Ok(reply)
}

fn asked(
    link: &Link,
    config: &Mutex<Config>,
    turn: &Turn,
    front: &dyn Front,
) -> Result<Reply, Refusal> {
    let mut waits = 0;
    let mut renewed = false;
    loop {
        let current = held(config).clone();
        let failure = match once(link, &current, turn, front) {
            Ok(reply) => return Ok(reply),
            Err(failure) => failure,
        };
        let refusal = failure.refusal;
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
            return Err(refusal);
        }
    }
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
        fold: Fold::new(),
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
    fold: Fold,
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
mod tests {
    use super::{Link, ask};
    use sdk::{Block, Config, Kind, Tokens};
    use std::sync::Mutex;
    use testkit::{Bench, Lines, Screen, turn};

    fn asked(bench: &Bench, screen: &Screen, config: &Mutex<Config>) -> Result<Vec<Block>, Kind> {
        let ctx = bench.ctx();
        let link = Link {
            provider: &Lines,
            ctx: &ctx,
            model: None,
            veil: None,
        };
        ask(&link, config, &turn(), screen)
            .map(|reply| reply.blocks)
            .map_err(|refusal| refusal.kind)
    }

    fn signed_in() -> Mutex<Config> {
        Mutex::new(Config {
            auth: Some(Tokens {
                access_token: "old".to_string(),
                refresh_token: "again".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        })
    }

    #[test]
    fn a_streamed_answer_becomes_blocks_and_reaches_the_screen_as_it_arrives() {
        let bench = Bench::default();
        bench.answer(
            200,
            &[
                "{\"text\":\"Hel\"}\n{\"te",
                "xt\":\"lo\"}\n{\"done\":true}\n",
            ],
        );
        let screen = Screen::default();
        let blocks = asked(&bench, &screen, &Mutex::default());
        assert_eq!(blocks, Ok(vec![Block::Text("Hello".to_string())]));
        assert_eq!(screen.said(), "Hello");
    }

    #[test]
    fn a_busy_model_is_tried_again_after_a_wait() {
        let bench = Bench::default();
        bench.answer(529, &["busy"]);
        bench.answer(200, &["{\"text\":\"ok\"}\n{\"done\":true}\n"]);
        let screen = Screen::default();
        let blocks = asked(&bench, &screen, &Mutex::default());
        assert_eq!(blocks, Ok(vec![Block::Text("ok".to_string())]));
        assert_eq!(bench.slept(), 1);
        assert_eq!(screen.notes().len(), 1);
    }

    #[test]
    fn it_gives_up_after_three_waits() {
        let bench = Bench::default();
        for _ in 0..4 {
            bench.answer(529, &["busy"]);
        }
        let result = asked(&bench, &Screen::default(), &Mutex::default());
        assert_eq!(result, Err(Kind::Overloaded));
        assert_eq!(bench.slept(), 1 + 2 + 4);
        assert_eq!(bench.requests().len(), 4);
    }

    #[test]
    fn an_answer_cut_after_text_was_shown_is_not_sent_again() {
        let bench = Bench::default();
        bench.answer(200, &["{\"text\":\"half\"}\n"]);
        let result = asked(&bench, &Screen::default(), &Mutex::default());
        assert_eq!(result, Err(Kind::Network));
        assert_eq!(bench.requests().len(), 1);
    }

    #[test]
    fn an_expired_sign_in_is_renewed_once_and_the_new_token_is_kept() {
        let bench = Bench::default();
        bench.answer(401, &["expired"]);
        bench.reply(200, "fresh");
        bench.answer(200, &["{\"text\":\"ok\"}\n{\"done\":true}\n"]);
        let config = signed_in();
        let blocks = asked(&bench, &Screen::default(), &config);
        assert_eq!(blocks, Ok(vec![Block::Text("ok".to_string())]));
        assert_eq!(config.lock().unwrap().access_token(), "fresh");
    }

    #[test]
    fn a_sign_in_that_cannot_be_renewed_is_reported_as_unauthorized() {
        let bench = Bench::default();
        bench.answer(401, &["expired"]);
        let result = asked(&bench, &Screen::default(), &Mutex::default());
        assert_eq!(result, Err(Kind::Unauthorized));
        assert_eq!(bench.requests().len(), 1);
    }

    #[test]
    fn a_refusal_never_carries_the_request_headers() {
        let bench = Bench::default();
        bench.answer(400, &["bad request"]);
        let ctx = bench.ctx();
        let link = Link {
            provider: &Lines,
            ctx: &ctx,
            model: None,
            veil: None,
        };
        let config = Mutex::new(Config {
            api_key: "sk-secret".to_string(),
            ..Config::default()
        });
        let refusal = ask(&link, &config, &turn(), &Screen::default()).unwrap_err();
        assert!(!refusal.message.contains("sk-secret"));
    }

    #[test]
    fn cancelling_stops_the_stream_and_keeps_what_arrived() {
        let bench = Bench::default();
        bench.answer(200, &["{\"text\":\"one\"}\n", "{\"text\":\"two\"}\n"]);
        let screen = Screen::default();
        screen.cancel_after_shows(1);
        let blocks = asked(&bench, &screen, &Mutex::default());
        assert_eq!(blocks, Ok(vec![Block::Text("one".to_string())]));
    }

    #[test]
    fn an_error_event_in_the_stream_is_the_refusal() {
        let bench = Bench::default();
        bench.answer(200, &["{\"error\":\"too_long\"}\n"]);
        let result = asked(&bench, &Screen::default(), &Mutex::default());
        assert_eq!(result, Err(Kind::TooLong));
    }
}
