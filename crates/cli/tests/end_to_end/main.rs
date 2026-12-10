#![cfg(test)]

mod commands;
mod connectors;
mod mock;
mod scenarios;

use cli::app::App;
use cli::app::startup::parts;
use cli::commands::handle;
use cli::screen::Screen;
use harness::{Host, Session};
use mock::{Mock, Offline};
use sdk::Platform;
use std::io::{self, Write};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use testkit::{Bench, Memory};
use ui::terminal::Terminal;
use ui::theme::strip;

const BYPASS: usize = 3;
const NOTES: &str = "/work/beta-demo/notes.md";

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Sink {
    fn text(&self) -> String {
        strip(&String::from_utf8_lossy(&self.0.lock().unwrap()))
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

#[derive(Default)]
struct World {
    bench: Bench,
    disk: Memory,
    sink: Sink,
}

fn played(world: &World, mode: usize, inputs: &[&str]) -> Vec<Result<(), String>> {
    opened(world, mode, true, inputs)
}

fn opened(world: &World, mode: usize, model: bool, inputs: &[&str]) -> Vec<Result<(), String>> {
    with_app(world, mode, model, |app| {
        inputs.iter().map(|input| handle(app, input)).collect()
    })
}

fn with_app<T>(
    world: &World,
    mode: usize,
    model: bool,
    act: impl FnOnce(&mut App<'_, Sink>) -> T,
) -> T {
    let ui = Arc::new(Mutex::new(Terminal::new(
        world.sink.clone(),
        Vec::new(),
        false,
    )));
    let screen = Screen::new(Arc::clone(&ui));
    let http = Offline {
        real: &world.bench,
        pace: Duration::ZERO,
    };
    let store = builtin::store::JsonFiles {
        files: &world.disk,
        home: "/home".to_string(),
    };
    let host = Host {
        files: &world.disk,
        store: &store,
        shell: &world.disk,
        front: &screen,
        http: &http,
        clock: &world.bench,
        random: &world.bench,
        browser: &world.bench,
        callback: &world.bench,
        platform: Platform {
            os: "macos".to_string(),
            arch: "aarch64".to_string(),
        },
        root: "/work".to_string(),
        home: "/home".to_string(),
    };
    let services = builtin::tools::connector::Shared::default();
    let mut scripted = parts(&services, &host);
    scripted.providers.push(Box::new(Mock));
    let mut session = Session::open(scripted, &host).unwrap();
    if model {
        let key = [("key".to_string(), "test".to_string())];
        session.connect(mock::ID, &key).unwrap();
        session.set_model(mock::MODEL).unwrap();
    }
    let mut app = App::new(ui, &screen, &host, (session, services), false);
    app.session.mode().store(mode, Ordering::SeqCst);
    act(&mut app)
}

fn all_ok(results: &[Result<(), String>]) {
    for result in results {
        assert_eq!(result, &Ok(()));
    }
}
