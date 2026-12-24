#![cfg(test)]

mod background;
mod board;
mod caching;
mod commands;
mod connectors;
#[path = "../doubles/gateway.rs"]
mod gateway;
mod lsp;
mod memory;
mod metrics;
mod mock;
mod print;
mod records;
mod renewing;
mod resuming;
mod scenarios;
mod telemetry;
mod veil;
mod watches;

use ::commands::Host;
use ::commands::views::connectors::catalog::{self, Catalog};
use ::commands::{App, handle};
use builtin::tools::connector::Shared;
use builtin::tools::lsp::bundle::Bundled;
use builtin::tools::run_command::{self, Queue};
use cli::app::Hub;
use cli::app::startup::{languages, parts, tracer};
use cli::print::{Format, Printer};
use harness::{Parts, Session};
use mock::{Mock, Offline, Tape};
use sdk::Platform;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use testkit::{Bench, Memory, ScriptedHttp};

const BYPASS: usize = 3;
const NOTES: &str = "/work/demo-project/notes.md";

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Sink {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }

    fn shown(&self) -> String {
        let mut shown = String::new();
        for event in self
            .text()
            .lines()
            .filter_map(|line| json::parse(line).ok())
        {
            flattened(&event, &mut shown);
        }
        shown
    }
}

fn flattened(value: &json::Value, into: &mut String) {
    match value {
        json::Value::String(text) => {
            into.push_str(text);
            into.push('\n');
        }
        json::Value::Array(items) => items.iter().for_each(|each| flattened(each, into)),
        json::Value::Object(fields) => fields.iter().for_each(|(_, each)| flattened(each, into)),
        _ => {}
    }
}

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Unplugged;

impl ::commands::Plugins for Unplugged {
    fn installed(&self) -> Vec<::commands::Plugged> {
        Vec::new()
    }

    fn install(&self, _from: &str) -> Result<::commands::Plugged, String> {
        Err("no plugins in these tests".to_string())
    }

    fn remove(&self, _name: &str) -> Result<(), String> {
        Err("no plugins in these tests".to_string())
    }

    fn models(&self) -> Vec<builtin::agents::choices::Role> {
        vec![builtin::agents::choices::Role {
            plugin: "flow".to_string(),
            name: "audit".to_string(),
        }]
    }
}

#[derive(Default)]
struct World {
    bench: Bench,
    disk: Memory,
    sink: Sink,
    tape: Tape,
    collector: ScriptedHttp,
    bundles: Vec<builtin::tools::lsp::bundle::Bundle>,
    watched: bool,
    place: &'static str,
}

fn watched() -> World {
    World {
        watched: true,
        ..World::default()
    }
}

struct Watched<'a>(&'a Printer<Sink>, bool);

impl sdk::Front for Watched<'_> {
    fn show(&self, event: &sdk::Show) {
        self.0.show(event);
    }

    fn approve(&self, request: &sdk::front::Request) -> sdk::Answer {
        self.0.approve(request)
    }

    fn ask(&self, questions: &[sdk::Question]) -> Option<Vec<Vec<String>>> {
        self.0.ask(questions)
    }

    fn cancelled(&self) -> bool {
        self.0.cancelled()
    }

    fn attended(&self) -> bool {
        self.1 || self.0.attended()
    }

    fn stopped(&self, id: &str) -> bool {
        self.0.stopped(id)
    }

    fn heard(&self, id: &str) -> Option<String> {
        self.0.heard(id)
    }
}

fn played(world: &World, mode: usize, inputs: &[&str]) -> Vec<Result<(), String>> {
    opened(world, mode, true, inputs)
}

fn opened(world: &World, mode: usize, model: bool, inputs: &[&str]) -> Vec<Result<(), String>> {
    with_app(world, mode, model, |app| {
        inputs.iter().map(|input| handle(app, input)).collect()
    })
}

fn with_app<T>(world: &World, mode: usize, model: bool, act: impl FnOnce(&mut App<'_>) -> T) -> T {
    assembled(world, (mode, model), act)
}

type Lent<'a> = (
    &'a dyn sdk::Front,
    &'a dyn sdk::ports::Http,
    &'a dyn sdk::ports::Vault,
);

fn host_on<'a>(
    world: &'a World,
    (front, http, vault): Lent<'a>,
    (config, tracer): (Option<json::Value>, Option<&'a dyn sdk::Tracer>),
) -> Host<'a> {
    Host {
        core: harness::Host {
            config,
            front,
            http,
            clock: &world.bench,
            random: &world.bench,
            tracer,
            platform: Platform {
                os: "macos".to_string(),
                arch: "aarch64".to_string(),
            },
            root: match world.place {
                "" => "/work".to_string(),
                place => place.to_string(),
            },
            lent: harness::Lent {
                files: &world.disk,
                shell: &world.disk,
                vault,
                browser: &world.bench,
                callback: &world.bench,
            },
        },
        env: &world.disk,
        home: "/home".to_string(),
    }
}

fn assembled<T>(
    world: &World,
    (mode, model): (usize, bool),
    act: impl FnOnce(&mut App<'_>) -> T,
) -> T {
    let screen = Printer::new(world.sink.clone(), Format::Jsonl);
    let http = Offline {
        real: &world.bench,
        pace: Duration::ZERO,
    };
    let store = builtin::store::JsonFiles {
        files: &world.disk,
        home: "/home".to_string(),
    };
    let exporter = tracer(&store, &world.collector, &world.disk).unwrap();
    let vault = builtin::store::JsonVault {
        files: &world.disk,
        home: "/home".to_string(),
    };
    let config = builtin::store::Store::config(&store).unwrap();
    let tracer = exporter.as_ref().map(|each| each as &dyn sdk::Tracer);
    let front = Watched(&screen, world.watched);
    let host = host_on(world, (&front, &http, &vault), (config, tracer));
    let services = builtin::tools::connector::Shared::default();
    let current = builtin::modes::Current::default();
    let (mut scripted, languages, commands, (signins, shelled)) =
        scripted(world, &services, &host, &current);
    let configured = builtin::store::configured(&host.home, Vec::new());
    scripted.hooks.push(configured);
    let mut session = Session::open(scripted, &host.core).unwrap();
    if model {
        let key = [("key".to_string(), "test".to_string())];
        ::commands::signing::connect((&mut session, &signins, &host, &Unplugged), mock::ID, &key)
            .unwrap();
        session.set_model(mock::MODEL).unwrap();
    }
    let opened = (session, signins, shelled, services, languages, plugged());
    let (session, signins, shelled, services, languages, catalog) = opened;
    let opened = (
        session, signins, shelled, services, languages, catalog, commands, current,
    );
    let ports = (&Hub as _, &Unplugged as _);
    let mut app = App::new(&screen, &host, ports, opened, false);
    app.mode.set(mode);
    act(&mut app)
}

type Signed<'a> = (
    builtin::signin::Signins<'a>,
    builtin::hooks::shelled::Shelled,
);

type Scripted<'a> = (Parts<'a>, Bundled, Queue, Signed<'a>);

fn scripted<'a>(
    world: &World,
    services: &Shared,
    host: &'a Host<'a>,
    mode: &builtin::modes::Current,
) -> Scripted<'a> {
    let signins =
        builtin::signin::Signins::load(host.config.as_ref(), host.lent.vault, host.env).unwrap();
    let own = builtin::project::found(&world.disk, "/work");
    let providers = signins.instances(vec![Arc::new(gateway::Gateway)]).unwrap();
    let mut scripted = parts(
        providers,
        services,
        host,
        (own, &builtin::project::Brought::default()),
        &json::Value::Null,
        mode,
    );
    let (tool, commands) = run_command::tool();
    scripted.tools.push(tool);
    let servers = builtin::tools::lsp::Servers::default();
    let languages = languages(&mut scripted, servers, world.bundles.clone());
    let mock = signins.instance(Arc::new(Mock {
        tape: Arc::clone(&world.tape),
    }));
    scripted.providers.push(mock.unwrap());
    let shelled = builtin::hooks::shelled::Shelled::default();
    scripted.hooks.extend(shelled.hooks());
    (scripted, languages, commands, (signins, shelled))
}

fn plugged() -> Catalog {
    let offered = json::parse(::commands::fixtures::PLUGGED).unwrap();
    let listed = |key: &str| {
        offered
            .get(key)
            .and_then(json::Value::as_array)
            .unwrap()
            .to_vec()
    };
    let mut catalog = Catalog::default();
    for each in listed("connectors") {
        catalog.add(catalog::preset(&each).unwrap()).unwrap();
    }
    for each in listed("watches") {
        catalog.watch(catalog::watching(&each).unwrap()).unwrap();
    }
    catalog
}

fn all_ok(results: &[Result<(), String>]) {
    for result in results {
        assert_eq!(result, &Ok(()));
    }
}
