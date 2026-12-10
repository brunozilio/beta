mod commands;
mod connectors;
mod mock;
mod scenarios;

use crate::app::App;
use crate::app::startup::{parts, rails};
use crate::commands::handle;
use crate::screen::Screen;
use harness::{Host, Session};
use mock::{Mock, Offline};
use sdk::Platform;
use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;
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
    let host = Host {
        files: &world.disk,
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
    let services = Rc::new(RefCell::new(Vec::new()));
    let mut scripted = parts(&services);
    scripted.providers.push(Box::new(Mock));
    let mut session = Session::open(scripted, rails(&world.disk, "/work"), &host).unwrap();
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
