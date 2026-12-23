use browser::Home;
use json::Value;
use std::io::{BufRead, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

const SCREEN: &str = ":99";
const SOCKET: &str = "/tmp/.X11-unix/X99";
const UP: Duration = Duration::from_secs(60);
const LOOK: Duration = Duration::from_millis(200);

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
        .env("DISPLAY", SCREEN)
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
        "--window-size=1280,800".to_string(),
        format!("--user-data-dir={}", folder.join("profile").display()),
        format!("--load-extension={}", extension.display()),
        "about:blank".to_string(),
    ]
}

fn told(problem: &str) -> Value {
    let text = |kind: &str, value: &str| (kind.to_string(), Value::String(value.to_string()));
    let part = Value::Object(vec![text("type", "text"), text("text", problem)]);
    Value::Object(vec![
        ("content".to_string(), Value::Array(vec![part])),
        ("isError".to_string(), Value::Bool(true)),
    ])
}

fn answered(home: &Home, line: &str) -> Value {
    let asked = json::parse(line).unwrap_or(Value::Null);
    let name = asked
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let input = asked.get("input").cloned().unwrap_or(Value::Null);
    let cancel = AtomicBool::new(false);
    let answer = browser::relayed::run(home, (name, &input), &cancel);
    answer.unwrap_or_else(|problem| told(&problem))
}

pub(super) fn waited(what: &str, within: Duration, ready: &dyn Fn() -> bool) -> Result<(), String> {
    let since = Instant::now();
    while !ready() {
        if since.elapsed() >= within {
            return Err(format!("the station's {what} did not come up"));
        }
        thread::sleep(LOOK);
    }
    Ok(())
}

pub fn serve() -> Result<(), String> {
    let folder = std::env::var_os("HOME").ok_or("the station has no home folder")?;
    let folder = std::path::PathBuf::from(folder);
    let home = Home::own(&folder);
    browser::configure(home.clone());
    browser::folder()?;
    let screen = [
        SCREEN,
        "-screen",
        "0",
        "1280x900x24",
        "-nolisten",
        "tcp",
        "-nolisten",
        "local",
    ];
    let _screen = spawned("Xvfb", &screen.map(str::to_string))?;
    waited("screen", UP, &|| Path::new(SOCKET).exists())?;
    let _browser = spawned("chromium", &chromium(&folder, &home.extension()))?;
    waited("browser", UP, &|| {
        browser::connected().is_ok_and(|each| !each.is_empty())
    })?;
    let mut output = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|error| error.to_string())?;
        let answer = answered(&home, &line).to_json();
        writeln!(output, "{answer}")
            .and_then(|()| output.flush())
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}
