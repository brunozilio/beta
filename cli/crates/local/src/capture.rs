use crate::gauges::{Gauges, label};
use crate::sandbox::{Sandbox, Single};
use crate::station::{built, image};
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;
use toolbox::prototype::PICTURE;

const WIDE: (u32, u32) = (320, 1600);
const TALL: (u32, u32) = (200, 2400);
const LONGEST: usize = 2_000;
const NEEDED: u64 = 700 * 1024 * 1024;
const LOOK: Duration = Duration::from_millis(50);
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const SIDES: usize = 16;
const TOLD: usize = 400;
const RUNS: [&str; 18] = [
    "--rm",
    "--init",
    "--cap-drop",
    "ALL",
    "--security-opt",
    "no-new-privileges",
    "--pids-limit",
    "1024",
    "--memory",
    "900m",
    "--memory-swap",
    "1800m",
    "--shm-size",
    "256m",
    "-e",
    "HOME=/tmp",
    "-w",
    "/tmp",
];
const TAKES: &str = r#"(exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null || { echo "nothing answers on port $1 of the prototype; serve it there first"; exit 3; }
takes() {
  timeout 60 chromium --headless --no-sandbox --disable-gpu --disable-dev-shm-usage --hide-scrollbars --virtual-time-budget=8000 "--window-size=$3" "--screenshot=/tmp/$1.png" "$2" >/dev/null 2>/tmp/said && [ -s "/tmp/$1.png" ]
}
takes page "http://127.0.0.1:$1$2" "$3" || { echo "the browser took no picture: $(tail -n 1 /tmp/said)"; exit 4; }
takes blank "data:text/html," "$3" || { echo "the browser took no picture: $(tail -n 1 /tmp/said)"; exit 4; }
[ "$(wc -c < /tmp/page.png)" -gt "$(($(wc -c < /tmp/blank.png) + 64))" ] || { echo "the page is blank: it drew one flat color"; exit 5; }
cat /tmp/page.png"#;

const SILENT: &str = "nothing answers on port";
const BLANK: &str = "the page is blank";

static BUILDING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    pub port: u16,
    pub path: String,
    pub width: u32,
    pub height: u32,
}

impl Shot {
    pub fn checked(&self) -> Result<(), String> {
        let side = |size: u32, (least, most): (u32, u32)| (least..=most).contains(&size);
        if self.port == 0 || !side(self.width, WIDE) || !side(self.height, TALL) {
            return Err(format!(
                "a picture needs a port, a width from {} to {} and a height from {} to {}",
                WIDE.0, WIDE.1, TALL.0, TALL.1
            ));
        }
        let plain = self.path.bytes().all(|byte| byte.is_ascii_graphic());
        match self.path.starts_with('/') && plain && self.path.len() <= LONGEST {
            true => Ok(()),
            false => Err(
                "the page is a path of the prototype that starts with / and has its spaces and accents encoded, such as /orders?tab=open"
                    .to_string(),
            ),
        }
    }
}

pub fn ready(runtime: &str, cancelled: &dyn Fn() -> bool) -> Result<(), String> {
    let _one = BUILDING.lock().unwrap_or_else(PoisonError::into_inner);
    built(runtime, cancelled)
}

pub fn command(
    (runtime, container): (&str, &str),
    (user, marks): (&str, &[String]),
    shot: &Shot,
) -> Result<(Command, Single), String> {
    shot.checked()?;
    let once = Single::fresh(runtime)?;
    let mut line = Command::new(runtime);
    line.arg("run").args(RUNS);
    line.args(["--name", once.name(), "--user", user]);
    line.args(["--network", &format!("container:{container}")]);
    for mark in marks {
        line.args(["--label", mark]);
    }
    line.args([&image(), "bash", "-c", TAKES, "bash"]);
    line.args([shot.port.to_string(), shot.path.clone()]);
    line.arg(format!("{},{}", shot.width, shot.height));
    line.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Ok((line, once))
}

fn side(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..at + 4)?;
    Some(u32::from_be_bytes(four.try_into().ok()?))
}

fn picture((taken, said): (bool, Vec<u8>), shot: &Shot) -> Result<Vec<u8>, String> {
    if !taken {
        let told = String::from_utf8_lossy(&said);
        let told: String = told.trim().chars().take(TOLD).collect();
        return Err(match told.is_empty() {
            true => "the browser ended without a picture; try again".to_string(),
            false => told,
        });
    }
    let sides = (side(&said, SIDES), side(&said, SIDES + 4));
    match said.starts_with(SIGNATURE) && sides == (Some(shot.width), Some(shot.height)) {
        true if said.len() as u64 <= PICTURE => Ok(said),
        true => Err("the picture is over 5 MB, more than the board keeps; make the screen smaller or use lighter images".to_string()),
        false => Err("the browser answered something that is not the picture asked".to_string()),
    }
}

fn roomy(free: Option<u64>) -> Result<(), String> {
    match free {
        Some(free) if free < NEEDED => {
            Err("the server has too little free memory to run a prototype now".to_string())
        }
        _ => Ok(()),
    }
}

pub fn room() -> Result<(), String> {
    let memory = Gauges::new(Path::new("/"), "").memory();
    roomy(memory.ok().map(|(used, total)| total - used))
}

pub fn unanswered(why: &str) -> bool {
    why.starts_with(SILENT)
}

pub fn blank(why: &str) -> bool {
    why.starts_with(BLANK)
}

fn answered(mut child: Child, cancelled: &dyn Fn() -> bool) -> Result<(bool, Vec<u8>), String> {
    let output = child.stdout.take();
    let reading = thread::spawn(move || {
        let mut said = Vec::new();
        if let Some(output) = output {
            let _ = output.take(PICTURE + 1).read_to_end(&mut said);
        }
        said
    });
    while !reading.is_finished() {
        if cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("cancelled".to_string());
        }
        thread::sleep(LOOK);
    }
    let said = reading.join().unwrap_or_default();
    let status = child.wait().is_ok_and(|status| status.success());
    Ok((status, said))
}

fn started(mut line: Command) -> Result<Child, String> {
    let child = line.spawn();
    child.map_err(|error| format!("the picture could not be taken: {error}"))
}

impl Sandbox {
    pub fn captured(&self, shot: &Shot, cancelled: &dyn Fn() -> bool) -> Result<Vec<u8>, String> {
        shot.checked()?;
        self.awaited(cancelled)?;
        if let Some(line) = self.pictured(shot)? {
            return picture(answered(started(line)?, cancelled)?, shot);
        }
        room()?;
        let housed = self.housed()?;
        ready(&housed.runtime, cancelled)?;
        let task = std::env::var(toolbox::tasks::variable()).unwrap_or_default();
        let marks: Vec<String> = match task.is_empty() {
            true => Vec::new(),
            false => vec![format!("{}={task}", label())],
        };
        let user = format!("{}:{}", housed.user.0, housed.user.1);
        let place = (housed.runtime.as_str(), housed.container.as_str());
        let (line, once) = command(place, (&user, &marks), shot)?;
        let told = answered(started(line)?, cancelled);
        if told.is_err() {
            once.end();
        }
        picture(told?, shot)
    }
}

#[cfg(test)]
mod tests;
