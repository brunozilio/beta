use super::super::Screen;
use super::*;
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front};
use std::io;
use std::time::{Duration, Instant};
use ui::board::Job;
use ui::terminal::Event;

#[derive(Clone, Default)]
struct Frames(Arc<Mutex<String>>);

impl Frames {
    fn text(&self) -> String {
        toolbox::ansi::strip(&lock(&self.0))
    }
}

impl Write for Frames {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        lock(&self.0).push_str(&String::from_utf8_lossy(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Idle;

impl Background for Idle {
    fn jobs(&self) -> Vec<Job> {
        Vec::new()
    }

    fn log(&self, _: &str) -> String {
        String::new()
    }

    fn stop_job(&self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn stop_agent(&self, _: &str) {}

    fn tell_agent(&self, _: &str, _: &str) {}

    fn fed(&self) -> Vec<ui::live::Fed> {
        Vec::new()
    }
}

const PHONE: u64 = 7;

fn until<T>(mut found: impl FnMut() -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        if let Some(value) = found() {
            return value;
        }
        assert!(started.elapsed() < Duration::from_secs(5), "timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

fn screen() -> (Screen<Frames>, Frames) {
    let main = Terminal::new(Frames::default(), Vec::new(), false);
    let screen = Screen::new(Arc::new(Mutex::new(main)));
    let phone = Frames::default();
    let out = phone.clone();
    screen.mirror(Box::new(move |_| out.clone()), Box::new(|_| Box::new(Idle)));
    (screen, phone)
}

fn join(screen: &Screen<Frames>) {
    screen.mirrors.heard(Phone::Joined {
        phone: PHONE,
        seat: None,
        columns: 40,
        rows: 20,
    });
    until(|| screen.mirrors.find(PHONE));
}

fn typed(screen: &Screen<Frames>, keys: &str) {
    screen.mirrors.heard(Phone::Typed {
        phone: PHONE,
        keys: keys.to_string(),
    });
}

#[test]
fn a_phone_that_joins_late_sees_the_conversation_so_far_and_what_follows() {
    let (screen, phone) = screen();
    screen.echo("fix the login page").unwrap();
    screen.notice("Reading the routes").unwrap();
    join(&screen);
    let first = phone.text();
    assert!(first.contains("fix the login page") && first.contains("Reading the routes"));
    screen.print("Done: the form posts again.").unwrap();
    assert!(phone.text().contains("Done: the form posts again."));
}

#[test]
fn keys_typed_on_the_phone_come_back_as_a_line_from_that_phone() {
    let (screen, _) = screen();
    join(&screen);
    typed(&screen, "hello\r");
    let polled = until(|| screen.poll(false).unwrap());
    assert_eq!(polled, (Some(PHONE), Event::Line("hello".to_string())));
}

#[test]
fn a_phone_that_leaves_is_no_longer_drawn_or_polled() {
    let (screen, _) = screen();
    join(&screen);
    screen.mirrors.heard(Phone::Left { phone: PHONE });
    assert!(screen.mirrors.find(PHONE).is_none());
    assert_eq!(screen.views().len(), 1);
}

#[test]
fn an_approval_opens_on_the_phone_and_its_answer_is_taken() {
    let (screen, phone) = screen();
    join(&screen);
    let args = Value::Object(vec![(
        "command".to_string(),
        Value::String("cargo test".to_string()),
    )]);
    let request = Request {
        tool: "Bash",
        args: &args,
        preview: None,
        reason: None,
        from: None,
    };
    let answer = thread::scope(|scope| {
        let asking = scope.spawn(|| screen.approve(&request));
        until(|| {
            phone
                .text()
                .contains("Allow the Bash tool call?")
                .then_some(())
        });
        until(|| {
            typed(&screen, "\r");
            asking.is_finished().then_some(())
        });
        asking.join().unwrap()
    });
    assert_eq!(answer, Answer::Yes);
}

fn offered(tool: &str, command: &str) -> String {
    let (screen, phone) = screen();
    join(&screen);
    let field = ("command".to_string(), Value::String(command.to_string()));
    let args = Value::Object(vec![field]);
    let request = Request {
        tool,
        args: &args,
        preview: None,
        reason: None,
        from: None,
    };
    thread::scope(|scope| {
        let asking = scope.spawn(|| screen.approve(&request));
        until(|| phone.text().contains("Yes").then_some(()));
        thread::sleep(std::time::Duration::from_millis(300));
        until(|| {
            typed(&screen, "\x1b");
            asking.is_finished().then_some(())
        });
        assert_eq!(asking.join().unwrap(), Answer::No);
    });
    phone.text()
}

#[test]
fn an_approval_offers_always_for_the_command_asked_and_never_for_a_tracker_write() {
    let command = offered("Bash", "cargo test");
    assert!(command.contains("Always allow Bash(cargo"), "{command}");
    let write = offered("ConnectorPost", "cargo test");
    assert!(!write.contains("Always allow"), "{write}");
}

#[test]
fn clearing_the_conversation_draws_the_header_again_and_keeps_it_for_a_phone() {
    let main = Frames::default();
    let screen = Screen::new(Arc::new(Mutex::new(Terminal::new(
        main.clone(),
        Vec::new(),
        false,
    ))));
    let phone = Frames::default();
    let out = phone.clone();
    screen.mirror(Box::new(move |_| out.clone()), Box::new(|_| Box::new(Idle)));
    screen.welcome(vec!["  ~/work".to_string()]).unwrap();
    screen.echo("fix the login page").unwrap();
    lock(&main.0).clear();
    screen.play(Op::Clear).unwrap();
    assert!(main.text().contains("~/work"), "{}", main.text());
    join(&screen);
    let joined = phone.text();
    assert!(joined.contains("~/work"), "{joined}");
    assert!(!joined.contains("fix the login page"), "{joined}");
}

#[test]
fn the_context_share_follows_each_model_call_during_the_turn() {
    let (screen, phone) = screen();
    join(&screen);
    screen.prompt("", "model").unwrap();
    screen.measure(200_000);
    screen.show(&sdk::Show::Usage {
        input: 50_000,
        output: 10,
    });
    until(|| phone.text().contains("50.0k (25%)").then_some(()));
    assert_eq!(lock(&screen.mirrors.stage).settings.hint, "50.0k (25%)");
}

#[test]
fn no_share_is_shown_before_the_window_is_known() {
    let (screen, _) = screen();
    screen.show(&sdk::Show::Usage {
        input: 50_000,
        output: 10,
    });
    assert_eq!(lock(&screen.mirrors.stage).settings.hint, "");
}

#[test]
fn a_piped_screen_is_attended_only_while_a_phone_watches_it() {
    let (screen, _) = screen();
    assert!(!screen.attended());
    join(&screen);
    assert!(screen.attended());
    screen.mirrors.heard(Phone::Left { phone: PHONE });
    assert!(!screen.attended());
}
