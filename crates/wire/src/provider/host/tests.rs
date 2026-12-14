use super::Remote;
use crate::peer::{Answer, Asked, Fault, Handler, Party, Peer};
use crate::provider::{Declared, none};
use sdk::{Access, Config, Framing, Info, Pricing, Provider, Setting};
use std::io::pipe;
use std::sync::Arc;

struct Refusing;

impl Handler for Refusing {
    fn handle(&self, _peer: &Peer, asked: Asked<'_>) -> Answer {
        match asked.method {
            "catalog" => Err(Fault::from(
                "the account is locked; unlock it and list again",
            )),
            other => Err(Fault::from(format!("no {other} here"))),
        }
    }
}

fn declared(api: &'static str) -> Declared {
    Declared {
        info: Info {
            id: "far",
            name: "Far",
            label: "Far away",
            access: Access::Key,
            window: 1000,
            framing: Framing::Sse,
        },
        settings: vec![Setting {
            key: "api",
            default: api,
        }],
        pricing: Pricing::default(),
        session: false,
        plan_limits: false,
        web_search: false,
    }
}

fn party() -> Party {
    Party::new("far", "the far side", "start it again")
}

fn peers() -> (Arc<Peer>, Arc<Peer>) {
    let (reads, other_writes) = pipe().unwrap();
    let (other_reads, writes) = pipe().unwrap();
    let other = Peer::start(
        party(),
        Box::new(other_reads),
        Box::new(other_writes),
        Arc::new(Refusing),
    );
    let near = Peer::start(
        party(),
        Box::new(reads),
        Box::new(writes),
        Arc::new(Refusing),
    );
    (near, other)
}

#[test]
fn each_remote_answers_the_settings_it_was_declared_with_without_a_copy_of_its_own() {
    let (peer, _other) = peers();
    let first = Remote::new(
        Arc::clone(&peer),
        declared("https://one"),
        |_, method, params| none(method, params),
    );
    let second = Remote::new(peer, declared("https://two"), |_, method, params| {
        none(method, params)
    });
    assert_eq!(first.settings()[0].default, "https://one");
    assert_eq!(second.settings()[0].default, "https://two");
    assert!(std::ptr::eq(
        first.settings(),
        first.declared().settings.as_slice()
    ));
}

#[test]
fn a_catalog_the_other_side_refuses_is_an_error_not_an_empty_list() {
    let (peer, _other) = peers();
    let remote = Remote::new(peer, declared("https://one"), |_, method, params| {
        none(method, params)
    });
    let bench = testkit::Bench::default();
    let refused = remote
        .catalog(&bench.ctx(), &Config::default(), "")
        .unwrap_err();
    assert!(refused.contains("the account is locked"), "{refused}");
}
