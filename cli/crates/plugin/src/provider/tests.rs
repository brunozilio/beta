use crate::guest::Guest;
use crate::host::{Opened, open};
use crate::manifest::Manifest;
use json::Value;
use sdk::ports::{Arrival, Callback, Listening};
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Form, Frame, Framing, Info, Kind, Page,
    Provider, Refusal, Refused, Request, Session, Setting, State, TokenAnswer, Tokens,
};
use std::io::pipe;
use std::sync::Arc;
use testkit::Bench;

struct Sample;

const SETTINGS: &[Setting] = &[Setting {
    key: "api",
    default: "https://sample.example",
}];

impl Provider for Sample {
    fn info(&self) -> Info {
        Info {
            id: "sample",
            name: "Sample",
            label: "Sample AI",
            access: Access::Browser,
            window: 100_000,
            framing: Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn base(&self, ctx: &Ctx, _config: &Config) -> String {
        ctx.settings.get("api").to_string()
    }

    fn headers(&self, _ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        vec![("x-key".into(), config.api_key.clone())]
    }

    fn encode(&self, _ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        if input.config.api_key == "refuse" {
            return Err(Refusal {
                kind: Kind::Unauthorized,
                message: "sign in again".into(),
                retry_after_ms: None,
            });
        }
        Ok(Request {
            url: format!("{}/chat/{}", input.base, input.turn.model),
            headers: Vec::new(),
            body: Value::String(input.turn.system.clone()),
            state: State::new(0_usize),
            framing: Framing::Sse,
        })
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        let seen = state.get_mut::<usize>()?;
        *seen += frames.len();
        let mut events = vec![Event::Text(format!("{seen} frames"))];
        if end {
            events.push(Event::Done);
        }
        Ok(events)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        Refusal::new(
            Kind::Overloaded,
            format!("{} {}", refused.status, refused.body),
        )
    }

    fn catalog(&self, _ctx: &Ctx, _config: &Config, after: &str) -> Result<Option<Call>, String> {
        Ok((after.is_empty()).then(|| Call {
            url: "https://sample.example/models".into(),
            headers: Vec::new(),
            body: None,
        }))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, _value: &Value) -> Result<Page, String> {
        Err("no models today".into())
    }

    fn session(&self) -> Option<&dyn Session> {
        Some(self)
    }
}

fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    let state = ctx.random.token(8);
    let opened = ctx
        .browser
        .open(&format!("https://sample.example/login?state={state}"), None);
    let reply = ctx.http.post("https://sample.example/token", &[], "code")?;
    let refused = opened.err().unwrap_or_default();
    Ok(Config {
        api_key: format!(
            "{}:{}:{}:{refused}",
            reply.body,
            state.len(),
            ctx.clock.now_ms()
        ),
        ..Config::default()
    })
}

impl Session for Sample {
    fn refresh(&self, _ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        Some(Form {
            url: "https://sample.example/refresh".into(),
            content_type: "application/json",
            body: previous.refresh_token.clone(),
            headers: Vec::new(),
        })
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        Ok(Tokens {
            access_token: answer.body.to_string(),
            ..Tokens::default()
        })
    }
}

struct Plugged {
    opened: Opened,
    guest: Arc<Guest>,
    _peer: Arc<crate::peer::Peer>,
}

fn plugged() -> Plugged {
    plugged_with(sign_in)
}

fn plugged_with(sign: fn(&Ctx) -> Result<Config, String>) -> Plugged {
    let (host_reads, guest_writes) = pipe().unwrap();
    let (guest_reads, host_writes) = pipe().unwrap();
    let guest = Arc::new(Guest::new(crate::guest::Offer {
        providers: vec![Arc::new(Sample)],
        sign_ins: vec![("sample", sign)],
        tiers: vec![["sample", "small", "sample-mini"]],
        ..crate::guest::Offer::default()
    }));
    let peer = crate::peer::Peer::start(
        crate::host::guest(),
        Box::new(guest_reads),
        Box::new(guest_writes),
        guest.clone(),
    );
    let manifest = Manifest {
        name: "sample".into(),
        version: "1.0.0".into(),
        description: "A sample".into(),
        command: "sample".into(),
        page: None,
    };
    let opened = open(manifest, Box::new(host_reads), Box::new(host_writes)).unwrap();
    Plugged {
        opened,
        guest,
        _peer: peer,
    }
}

#[test]
fn a_plugin_provider_declares_itself_like_a_built_in_one() {
    let plugged = plugged();
    let opened = &plugged.opened;
    let [provider] = opened.providers.as_slice() else {
        panic!("one provider expected");
    };
    assert_eq!(provider.info(), Sample.info());
    assert_eq!(provider.settings(), SETTINGS);
    assert!(provider.session().is_some());
    assert!(provider.plan_limits().is_none());
}

#[test]
fn a_turn_is_encoded_and_its_stream_read_by_the_plugin_keeping_its_state() {
    let plugged = plugged();
    let (opened, guest) = (&plugged.opened, &plugged.guest);
    let provider = &opened.providers[0];
    let bench = Bench::default();
    let mut turn = testkit::turn();
    turn.model = "big".into();
    let config = Config::default();
    let input = EncodeInput {
        turn: &turn,
        model: None,
        config: &config,
        base: "https://sample.example",
    };
    let mut request = provider.encode(&bench.ctx(), &input).unwrap();
    assert_eq!(request.url, "https://sample.example/chat/big");
    let frame = Frame::Sse {
        event: "m".into(),
        data: "{}".into(),
    };
    let first = provider.frame(&mut request.state, &[frame.clone(), frame.clone()], false);
    assert_eq!(first, Ok(vec![Event::Text("2 frames".into())]));
    let last = provider.frame(&mut request.state, &[frame], true);
    assert_eq!(last, Ok(vec![Event::Text("3 frames".into()), Event::Done]));
    assert_eq!(guest.streams(), 1);
    drop(request);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(guest.streams(), 0);
}

#[test]
fn a_refusal_keeps_its_kind_across_the_wire() {
    let plugged = plugged();
    let opened = &plugged.opened;
    let provider = &opened.providers[0];
    let bench = Bench::default();
    let turn = testkit::turn();
    let config = Config {
        api_key: "refuse".into(),
        ..Config::default()
    };
    let input = EncodeInput {
        turn: &turn,
        model: None,
        config: &config,
        base: "",
    };
    let refusal = provider.encode(&bench.ctx(), &input).unwrap_err();
    assert_eq!(refusal.kind, Kind::Unauthorized);
    assert_eq!(refusal.message, "sign in again");
    let refused = Refused {
        status: 529,
        headers: &[],
        body: "busy",
    };
    assert_eq!(
        provider.classify(&refused),
        Refusal::new(Kind::Overloaded, "529 busy")
    );
}

#[test]
fn a_plugin_signs_in_through_the_ports_the_program_lends_it() {
    let plugged = plugged();
    let opened = &plugged.opened;
    let signs = &opened.sign_ins[0];
    assert_eq!(signs.id(), "sample");
    let bench = Bench::default();
    bench.at(42);
    bench.reply(200, "token");
    let config = signs.sign_in(&bench.ctx()).unwrap();
    assert_eq!(
        config.api_key,
        "token:8:42:this test does not use that port"
    );
}

#[test]
fn a_plugin_names_the_model_of_each_tier_of_its_providers() {
    let plugged = plugged();
    let wanted = ["sample", "small", "sample-mini"].map(String::from);
    assert_eq!(plugged.opened.tiers, [wanted]);
}

#[test]
fn the_optional_parts_and_plain_errors_work_as_in_the_program() {
    let plugged = plugged();
    let opened = &plugged.opened;
    let provider = &opened.providers[0];
    let bench = Bench::default();
    let ctx = bench.ctx();
    let config = Config::default();
    assert!(provider.catalog(&ctx, &config, "").unwrap().is_some());
    assert!(provider.catalog(&ctx, &config, "next").unwrap().is_none());
    assert_eq!(
        provider.page(&ctx, &config, &Value::Null),
        Err("no models today".into())
    );
    let session = provider.session().unwrap();
    let previous = Tokens {
        refresh_token: "r".into(),
        ..Tokens::default()
    };
    let form = session.refresh(&ctx, &previous).unwrap();
    assert_eq!(
        (form.content_type, form.body.as_str()),
        ("application/json", "r")
    );
    let answer = TokenAnswer {
        status: 200,
        body: "fresh",
        previous: None,
        now_ms: 1,
    };
    assert_eq!(session.tokens(&ctx, &answer).unwrap().access_token, "fresh");
    assert_eq!(provider.check(&config), Ok(()));
}

const QUESTION: &str = "Sign in through example.awsapps.com in us-east-1?";

struct Person(bool);

impl Callback for Person {
    fn listen(&self, _port: u16, _path: &str) -> Result<Listening, String> {
        Err("unused".to_string())
    }

    fn next(&self, _listener: usize, _state: &str, _others: &[&str]) -> Result<Arrival, String> {
        Err("unused".to_string())
    }

    fn code(&self, _answer: usize) -> Result<String, String> {
        Err("unused".to_string())
    }

    fn redirect(&self, _answer: usize, _to: &str) -> Result<(), String> {
        Err("unused".to_string())
    }

    fn confirm(&self, answer: usize, text: &str) -> Result<bool, String> {
        Ok(self.0 && answer == 3 && text == QUESTION)
    }

    fn finish(&self, _answer: usize, _error: Option<&str>) -> Result<(), String> {
        Err("unused".to_string())
    }
}

fn asking(ctx: &Ctx) -> Result<Config, String> {
    Ok(Config {
        api_key: format!("{:?}", ctx.callback.confirm(3, QUESTION)),
        ..Config::default()
    })
}

#[test]
fn a_plugin_asks_the_person_to_confirm_through_the_program_and_a_program_that_cannot_ask_refuses() {
    let plugged = plugged_with(asking);
    let signs = &plugged.opened.sign_ins[0];
    let bench = Bench::default();
    let answered = |callback: &dyn Callback| {
        let ctx = Ctx {
            callback,
            ..bench.ctx()
        };
        signs.sign_in(&ctx).unwrap().api_key
    };
    assert_eq!(answered(&Person(true)), "Ok(true)");
    assert_eq!(answered(&Person(false)), "Ok(false)");
    let unable = answered(&bench);
    assert!(unable.starts_with("Err(") && unable.contains("cannot ask you to confirm"));
}
