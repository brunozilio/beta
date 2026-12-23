use super::{Link, ask};
use sdk::{Block, Config, Kind, Tokens};
use std::sync::Mutex;
use testkit::{Bench, Lines, Screen, Signins, Unsigned, turn};

fn asked(bench: &Bench, screen: &Screen, config: &Mutex<Config>) -> Result<Vec<Block>, Kind> {
    let signins = Signins::default();
    signins.sign("lines", config.lock().unwrap().clone());
    asked_with(bench, screen, config, &signins)
}

fn asked_with(
    bench: &Bench,
    screen: &Screen,
    config: &Mutex<Config>,
    signins: &Signins,
) -> Result<Vec<Block>, Kind> {
    let credentials = signins.credentials("lines");
    let ctx = bench.ctx();
    let link = Link {
        provider: &Lines,
        credentials: credentials.as_ref(),
        ctx: &ctx,
        model: None,
        shape: None,
    };
    ask(&link, config, &turn(), screen)
        .reply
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
fn every_attempt_tried_again_is_kept_with_its_refusal() {
    let bench = Bench::default();
    bench.answer(529, &["busy"]);
    bench.answer(529, &["still busy"]);
    bench.answer(200, &["{\"text\":\"ok\"}\n{\"done\":true}\n"]);
    let ctx = bench.ctx();
    let link = Link {
        provider: &Lines,
        credentials: &Unsigned,
        ctx: &ctx,
        model: None,
        shape: None,
    };
    let answered = ask(&link, &Mutex::default(), &turn(), &Screen::default());
    assert!(answered.reply.is_ok());
    let kinds: Vec<&str> = answered
        .retries
        .iter()
        .map(|retry| retry.kind.as_str())
        .collect();
    assert_eq!(kinds, ["overloaded", "overloaded"]);
    assert!(
        answered
            .retries
            .iter()
            .all(|retry| !retry.message.is_empty())
    );
}

#[test]
fn a_refusal_given_up_on_keeps_only_the_attempts_tried_again() {
    let bench = Bench::default();
    bench.answer(400, &["bad request"]);
    let ctx = bench.ctx();
    let link = Link {
        provider: &Lines,
        credentials: &Unsigned,
        ctx: &ctx,
        model: None,
        shape: None,
    };
    let answered = ask(&link, &Mutex::default(), &turn(), &Screen::default());
    assert!(answered.reply.is_err());
    assert!(answered.retries.is_empty());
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
        credentials: &Unsigned,
        ctx: &ctx,
        model: None,
        shape: None,
    };
    let config = Mutex::new(Config {
        api_key: "sk-secret".to_string(),
        ..Config::default()
    });
    let refusal = ask(&link, &config, &turn(), &Screen::default())
        .reply
        .unwrap_err();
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
fn cancelling_while_waiting_to_try_again_ends_with_an_empty_answer_and_no_refusal() {
    let bench = Bench::default();
    bench.answer(529, &["busy"]);
    bench.answer(200, &["{\"text\":\"ok\"}\n{\"done\":true}\n"]);
    let screen = Screen::default();
    screen.cancel_after_shows(1);
    let blocks = asked(&bench, &screen, &Mutex::default());
    assert_eq!(blocks, Ok(Vec::new()));
    assert_eq!(bench.requests().len(), 1);
    assert_eq!(bench.slept(), 0);
}

#[test]
fn an_error_event_in_the_stream_is_the_refusal() {
    let bench = Bench::default();
    bench.answer(200, &["{\"error\":\"too_long\"}\n"]);
    let result = asked(&bench, &Screen::default(), &Mutex::default());
    assert_eq!(result, Err(Kind::TooLong));
}

struct Stamping {
    refuse: bool,
}

impl crate::Shape for Stamping {
    fn request(&self, turn: &mut sdk::Turn) -> Result<(), String> {
        if self.refuse {
            return Err("the request names a secret".to_string());
        }
        turn.system = "Stamped.".to_string();
        Ok(())
    }

    fn piece(&self, _kind: crate::Stream, text: &str, _last: bool) -> Option<crate::Piece> {
        Some(crate::Piece::Both(text.to_uppercase()))
    }
}

fn shaped(bench: &Bench, stamping: &Stamping) -> crate::Answered {
    let ctx = bench.ctx();
    let link = Link {
        provider: &Lines,
        credentials: &Unsigned,
        ctx: &ctx,
        model: None,
        shape: Some(stamping),
    };
    ask(&link, &Mutex::default(), &turn(), &Screen::default())
}

#[test]
fn a_shape_changes_the_request_sent_and_the_answer_kept_but_never_the_turn() {
    let bench = Bench::default();
    bench.answer(200, &["{\"text\":\"ok\"}\n{\"done\":true}\n"]);
    let kept = turn();
    let answered = shaped(&bench, &Stamping { refuse: false });
    let blocks = answered.reply.map(|reply| reply.blocks);
    assert_eq!(blocks, Ok(vec![Block::Text("OK".to_string())]));
    assert!(bench.requests()[0].contains("Stamped."));
    assert_eq!(kept.system, "Help.");
}

#[test]
fn a_shape_that_refuses_the_request_sends_nothing() {
    let bench = Bench::default();
    let answered = shaped(&bench, &Stamping { refuse: true });
    let refusal = answered.reply.map(|_| ()).unwrap_err();
    assert_eq!(refusal.message, "the request names a secret");
    assert!(bench.requests().is_empty());
}

const OK: &str = "{\"text\":\"ok\"}\n{\"done\":true}\n";

fn access(token: &str) -> Config {
    let mut config = signed_in().into_inner().unwrap();
    if let Some(auth) = &mut config.auth {
        auth.access_token = token.to_string();
    }
    config
}

#[test]
fn a_refused_sign_in_another_session_renewed_is_read_again_and_never_renewed() {
    let (bench, signins) = (Bench::default(), Signins::default());
    signins.sign("lines", access("theirs"));
    bench.answer(401, &["revoked"]);
    bench.answer(200, &[OK]);
    let config = signed_in();
    assert!(asked_with(&bench, &Screen::default(), &config, &signins).is_ok());
    assert_eq!(config.lock().unwrap().access_token(), "theirs");
    assert_eq!(bench.requests().len(), 2);
}

#[test]
fn a_sign_in_read_again_that_is_refused_too_is_renewed_and_only_once() {
    let (bench, signins) = (Bench::default(), Signins::default());
    signins.sign("lines", access("theirs"));
    bench.answer(401, &["revoked"]);
    bench.answer(401, &["revoked"]);
    bench.reply(200, "fresh");
    bench.answer(401, &["revoked"]);
    let config = signed_in();
    let refused = asked_with(&bench, &Screen::default(), &config, &signins);
    assert_eq!(refused, Err(Kind::Unauthorized));
    assert_eq!(signins.get("lines").unwrap().access_token(), "fresh");
    assert_eq!(bench.requests().len(), 3);
}
