use super::acting::{self, HEIGHT, WIDTH};
use super::desktop::NAME;
use super::{object, text};
use browser::Home;
use json::Value;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const SCREEN: &str = ":99";
const SOCKET: &str = "/tmp/.X11-unix/X99";
const UP: Duration = Duration::from_secs(60);
const IDLE: Duration = Duration::from_secs(10 * 60);
const LOOK: Duration = Duration::from_millis(100);

struct Ending(Child);

impl Drop for Ending {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawned(program: &str, arguments: &[String]) -> Result<Ending, String> {
    let child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{program} could not start ({error})"))?;
    Ok(Ending(child))
}

fn chromium(folder: &Path, extension: &Path) -> Vec<String> {
    vec![
        "--no-sandbox".to_string(),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--password-store=basic".to_string(),
        format!("--window-size={WIDTH},{HEIGHT}"),
        format!("--user-data-dir={}", folder.join("profile").display()),
        format!("--load-extension={}", extension.display()),
        "about:blank".to_string(),
    ]
}

fn waited(what: &str, within: Duration, ready: &dyn Fn() -> bool) -> Result<(), String> {
    let since = Instant::now();
    while !ready() {
        if since.elapsed() >= within {
            return Err(format!("the {what} on the server did not come up"));
        }
        thread::sleep(LOOK);
    }
    Ok(())
}

struct Place {
    folder: PathBuf,
    home: Home,
    chromium: Option<Ending>,
    _screen: Ending,
    _windows: Ending,
}

impl Place {
    fn open() -> Result<Place, String> {
        let folder = std::env::var_os("HOME").ok_or("the station has no home folder")?;
        let folder = PathBuf::from(folder);
        let home = Home::own(&folder);
        browser::configure(home.clone());
        browser::folder()?;
        let size = format!("{WIDTH}x{HEIGHT}x24");
        let screen = [SCREEN, "-screen", "0", &size, "-listen", "tcp"];
        let screen = spawned("Xvfb", &screen.map(str::to_string))?;
        waited("screen", UP, &|| Path::new(SOCKET).exists())?;
        Ok(Place {
            folder,
            home,
            chromium: None,
            _screen: screen,
            _windows: spawned("openbox", &[])?,
        })
    }

    fn browsing(&mut self) -> Result<(), String> {
        let open = |each: &mut Ending| matches!(each.0.try_wait(), Ok(None));
        if self.chromium.as_mut().is_some_and(open) {
            return Ok(());
        }
        let line = chromium(&self.folder, &self.home.extension());
        self.chromium = Some(spawned("chromium", &line)?);
        waited("browser", UP, &|| {
            browser::connected().is_ok_and(|each| !each.is_empty())
        })
    }

    fn ran(&mut self, name: &str, input: &Value) -> Result<Value, String> {
        if name == NAME {
            return acting::act(input);
        }
        self.browsing()?;
        browser::relayed::run(&self.home, (name, input), &AtomicBool::new(false))
    }

    fn answered(&mut self, line: &str) -> Value {
        let asked = json::parse(line).unwrap_or(Value::Null);
        let name = asked.get("name").and_then(Value::as_str);
        let input = asked.get("input").unwrap_or(&Value::Null);
        let answer = self.ran(name.unwrap_or_default(), input);
        object(vec![
            ("id", asked.get("id").cloned().unwrap_or(Value::Null)),
            ("answer", answer.unwrap_or_else(|problem| told(&problem))),
        ])
    }
}

fn told(problem: &str) -> Value {
    let part = object(vec![("type", text("text")), ("text", text(problem))]);
    object(vec![
        ("content", Value::Array(vec![part])),
        ("isError", Value::Bool(true)),
    ])
}

pub fn serve() -> Result<(), String> {
    let mut place = Place::open()?;
    let (sent, asked) = mpsc::channel();
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if sent.send(line).is_err() {
                return;
            }
        }
    });
    let mut output = std::io::stdout().lock();
    while let Ok(line) = asked.recv_timeout(IDLE) {
        writeln!(output, "{}", place.answered(&line).to_json())
            .and_then(|()| output.flush())
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
