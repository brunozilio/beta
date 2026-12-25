use std::collections::VecDeque;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::gauges::{Gauges, label};
use crate::sandbox::{Housed, Sandbox};

const LOOK: Duration = Duration::from_millis(100);
const DOCKERFILE: &str = include_str!("station/Dockerfile");
const PROGRAM: &str = "/usr/local/bin/station-program";
const REPLACED: &str = " (deleted)";
const HOME: &str = "HOME=/tmp/station";
const MEMORY: &str = "900m";
const WITH_SWAP: &str = "1800m";
const SHARED_MEMORY: &str = "256m";
const PROCESSES: &str = "1024";
const NEEDED: u64 = 500 * 1024 * 1024;
const BUILT: &str = "station.built";
const FRESH: u64 = 7 * 24 * 60 * 60;
const TOLD: usize = 3;
const LAST_WORDS: Duration = Duration::from_secs(1);
pub const WORD: &str = "station";

pub struct Station {
    runtime: String,
    name: String,
    container: String,
    pub child: Child,
    told: Option<JoinHandle<String>>,
}

fn last_lines(errors: impl Read) -> String {
    let mut kept = VecDeque::new();
    for line in BufReader::new(errors).split(b'\n').map_while(Result::ok) {
        let line = String::from_utf8_lossy(&line).trim().to_string();
        if !line.is_empty() {
            kept.push_back(line);
        }
        if kept.len() > TOLD {
            kept.pop_front();
        }
    }
    Vec::from(kept).join("; ")
}

impl Station {
    pub fn cause(&mut self) -> String {
        let since = Instant::now();
        while matches!(self.child.try_wait(), Ok(None)) && since.elapsed() < LAST_WORDS {
            thread::sleep(LOOK);
        }
        let _ = self.child.kill();
        let told = self.told.take().and_then(|reading| reading.join().ok());
        told.unwrap_or_default()
    }

    pub fn serves(&mut self, sandbox: &Sandbox) -> bool {
        let running = matches!(self.child.try_wait(), Ok(None));
        running
            && sandbox
                .housed()
                .is_ok_and(|housed| housed.container == self.container)
    }
}

impl Drop for Station {
    fn drop(&mut self) {
        let _ = quiet(&self.runtime, &["rm", "-f", &self.name]);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn quiet(runtime: &str, arguments: &[&str]) -> Result<bool, String> {
    Command::new(runtime)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .map_err(|error| format!("{runtime} could not start ({error})"))
}

pub(crate) fn image() -> String {
    let mut hasher = DefaultHasher::new();
    DOCKERFILE.hash(&mut hasher);
    let mark = hasher.finish();
    format!("localhost/{}-{WORD}:{mark:016x}", sys::brand::name())
}

fn waited(mut child: Child, cancelled: &dyn Fn() -> bool) -> Result<(bool, String), String> {
    let errors = child.stderr.take();
    let reading = thread::spawn(move || {
        let mut told = String::new();
        if let Some(mut errors) = errors {
            let _ = errors.read_to_string(&mut told);
        }
        told
    });
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok((status.success(), reading.join().unwrap_or_default()));
            }
            Ok(None) if !cancelled() => thread::sleep(LOOK),
            ended => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match ended {
                    Err(error) => format!("cannot build the image of the server's screen: {error}"),
                    _ => "cancelled".to_string(),
                });
            }
        }
    }
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |each| each.as_secs())
}

fn stale(built: &str, now: u64) -> bool {
    let built = built.trim().parse::<u64>();
    built.map_or(true, |built| now.saturating_sub(built) >= FRESH)
}

pub(crate) fn built(runtime: &str, cancelled: &dyn Fn() -> bool) -> Result<(), String> {
    let image = image();
    let label = format!("{{{{.Id}}}} {{{{index .Config.Labels \"{BUILT}\"}}}}");
    let found = Command::new(runtime)
        .args(["image", "inspect", "--format", &label, &image])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| format!("{runtime} could not start ({error})"))?;
    let kept = found.status.success();
    let told = String::from_utf8_lossy(&found.stdout);
    let (old, made) = told.trim().split_once(' ').unwrap_or_default();
    if kept && !stale(made, now()) {
        return Ok(());
    }
    match building(runtime, &image, cancelled) {
        Ok(()) if kept && !old.is_empty() => {
            let _ = quiet(runtime, &["image", "rm", old]);
            Ok(())
        }
        Err(_) if kept && !cancelled() => Ok(()),
        ended => ended,
    }
}

fn building(runtime: &str, image: &str, cancelled: &dyn Fn() -> bool) -> Result<(), String> {
    let label = format!("{BUILT}={}", now());
    let mut child = Command::new(runtime)
        .args([
            "build",
            "--pull",
            "--no-cache",
            "--label",
            &label,
            "-t",
            image,
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("{runtime} could not start ({error})"))?;
    if let Some(mut input) = child.stdin.take() {
        input
            .write_all(DOCKERFILE.as_bytes())
            .map_err(|error| format!("cannot build the image of the server's screen: {error}"))?;
    }
    match waited(child, cancelled)? {
        (true, _) => Ok(()),
        (false, told) => Err(format!(
            "cannot build the image of the server's screen, which needs the internet the first time: {}",
            told.lines().last().unwrap_or_default()
        )),
    }
}

fn arguments(housed: &Housed, name: &str, program: &str, task: &str) -> Vec<String> {
    let mut all: Vec<String> = [
        "run",
        "-i",
        "--rm",
        "--init",
        "--cap-drop",
        "ALL",
        "--security-opt",
        "no-new-privileges",
        "--pids-limit",
        PROCESSES,
        "--memory",
        MEMORY,
        "--memory-swap",
        WITH_SWAP,
        "--shm-size",
        SHARED_MEMORY,
        "-e",
        HOME,
    ]
    .map(str::to_string)
    .to_vec();
    let (user, group) = housed.user;
    let mut given = |flag: &str, value: String| all.extend([flag.to_string(), value]);
    given("--name", name.to_string());
    given("--user", format!("{user}:{group}"));
    given("--network", format!("container:{}", housed.container));
    given(
        "--mount",
        format!("type=bind,source={program},target={PROGRAM},readonly"),
    );
    if !task.is_empty() {
        given("--label", format!("{}={task}", label()));
    }
    all.extend([image(), PROGRAM.to_string(), WORD.to_string()]);
    all
}

fn roomy(free: Option<u64>) -> Result<(), String> {
    match free {
        Some(free) if free < NEEDED => Err(
            "the server has too little free memory to open its screen now; go on without it and try again later"
                .to_string(),
        ),
        _ => Ok(()),
    }
}

fn program() -> Result<String, String> {
    let program =
        std::env::current_exe().map_err(|error| format!("cannot find this program: {error}"))?;
    let program = program.to_string_lossy();
    Ok(program
        .strip_suffix(REPLACED)
        .unwrap_or(&program)
        .to_string())
}

pub fn start(sandbox: &Sandbox, cancelled: &dyn Fn() -> bool) -> Result<Station, String> {
    let memory = Gauges::new(Path::new("/"), "").memory();
    roomy(memory.ok().map(|(used, total)| total - used))?;
    let housed = sandbox.housed()?;
    built(&housed.runtime, cancelled)?;
    let name = format!("{}-{WORD}", housed.container);
    let task = std::env::var(toolbox::tasks::variable()).unwrap_or_default();
    let _ = quiet(&housed.runtime, &["rm", "-f", &name]);
    let mut child = Command::new(&housed.runtime)
        .args(arguments(&housed, &name, &program()?, &task))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("{} could not start ({error})", housed.runtime))?;
    let errors = child.stderr.take();
    let told = errors.map(|errors| thread::spawn(move || last_lines(errors)));
    Ok(Station {
        runtime: housed.runtime,
        name,
        container: housed.container,
        child,
        told,
    })
}

#[cfg(test)]
mod tests;
