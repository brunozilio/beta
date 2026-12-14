use super::*;
use crate::peer::{Asked, Fault, Handler, Party};
use crate::provider::unlent;
use std::io::pipe;
use std::sync::atomic::{AtomicUsize, Ordering};
use testkit::{Bench, Lines};

const ENCODED: &str =
    "{\"url\":\"test://lines/turn\",\"headers\":[],\"body\":{},\"state\":1,\"framing\":\"ndjson\"}";
const LOCKED: &str = "the keychain is locked; unlock it and send the message again";

struct Channel {
    failing: usize,
    asked: AtomicUsize,
}

impl Handler for Channel {
    fn handle(&self, _peer: &Peer, asked: Asked<'_>) -> Answer {
        match asked.method {
            "encode" => Ok(json::parse(ENCODED).unwrap()),
            "base" | "headers" if self.asked.fetch_add(1, Ordering::SeqCst) < self.failing => {
                Err(Fault::from(LOCKED))
            }
            "base" => Ok(Value::String("test://lines".into())),
            "headers" => Ok(json::parse("[[\"authorization\",\"Bearer k\"]]").unwrap()),
            other => Err(Fault::from(format!("the test channel has no {other}"))),
        }
    }
}

struct Silent;

impl Handler for Silent {
    fn handle(&self, _peer: &Peer, _asked: Asked<'_>) -> Answer {
        Err(Fault::from("the engine side takes no requests"))
    }
}

fn remote(failing: usize) -> (Remote, Arc<Peer>) {
    let (engine_reads, channel_writes) = pipe().unwrap();
    let (channel_reads, engine_writes) = pipe().unwrap();
    let channel = Channel {
        failing,
        asked: AtomicUsize::new(0),
    };
    let theirs = Peer::start(
        Party::new("engine", "the engine", "start it again"),
        Box::new(channel_reads),
        Box::new(channel_writes),
        Arc::new(channel),
    );
    let ours = Peer::start(
        Party::new("channel", "the channel", "start it again"),
        Box::new(engine_reads),
        Box::new(engine_writes),
        Arc::new(Silent),
    );
    (Remote::new(ours, Declared::of(&Lines), unlent), theirs)
}

fn encoded(remote: &Remote, bench: &Bench) -> Result<Request, Refusal> {
    let turn = testkit::turn();
    let config = Config::default();
    let input = EncodeInput {
        turn: &turn,
        model: None,
        config: &config,
        base: "",
    };
    remote.encode(&bench.ctx(), &input)
}

#[test]
fn a_channel_that_fails_to_give_its_headers_refuses_the_request_with_its_own_words() {
    let (remote, _channel) = remote(1);
    let bench = Bench::default();
    assert!(remote.headers(&bench.ctx(), &Config::default()).is_empty());
    let refusal = encoded(&remote, &bench).err().unwrap();
    assert_eq!(refusal.kind, Kind::Provider);
    assert_eq!(refusal.message, format!("headers failed: {LOCKED}"));
}

#[test]
fn a_channel_that_fails_to_give_its_address_refuses_the_request_instead_of_sending_it_nowhere() {
    let (remote, _channel) = remote(1);
    let bench = Bench::default();
    assert_eq!(remote.base(&bench.ctx(), &Config::default()), "");
    let refusal = encoded(&remote, &bench).err().unwrap();
    assert!(refusal.message.contains("base failed") && refusal.message.contains(LOCKED));
    assert!(encoded(&remote, &bench).is_ok());
}

#[test]
fn a_failure_the_channel_recovered_from_does_not_refuse_a_later_request() {
    let (remote, _channel) = remote(1);
    let bench = Bench::default();
    assert_eq!(remote.base(&bench.ctx(), &Config::default()), "");
    assert_eq!(
        remote.base(&bench.ctx(), &Config::default()),
        "test://lines"
    );
    assert!(encoded(&remote, &bench).is_ok());
}

#[test]
fn opening_the_same_provider_again_keeps_one_copy_of_its_settings() {
    let (first, _one) = remote(0);
    let (second, _other) = remote(0);
    assert!(!first.settings().is_empty());
    assert!(std::ptr::eq(first.settings(), second.settings()));
}
