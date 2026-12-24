use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::sandbox::Sandbox;

const LOOK: Duration = Duration::from_millis(100);

const BUILT: &str = "station.built";
const FRESH: u64 = 7 * 24 * 60 * 60;
const DOCKERFILE: &str = include_str!("station/Dockerfile");
const PROGRAM: &str = "/usr/local/bin/station-program";
const HOME: &str = "/tmp/station";
const MEMORY: &str = "2g";
const SHARED_MEMORY: &str = "1g";
const PROCESSES: &str = "1024";

pub struct Station {
    pub runtime: String,
    pub name: String,
    pub child: Child,
    told: Option<JoinHandle<String>>,
}

const TOLD: usize = 3;
const LAST_WORDS: Duration = Duration::from_secs(1);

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
}

impl Drop for Station {
    fn drop(&mut self) {
        let _ = Command::new(&self.runtime)
            .args(["rm", "-f", &self.name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn image() -> String {
    let mut hasher = DefaultHasher::new();
    DOCKERFILE.hash(&mut hasher);
    format!("{}-station:{:016x}", sys::brand::name(), hasher.finish())
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |each| each.as_secs())
}

fn stale(built: &str, now: u64) -> bool {
    let built = built.trim().parse::<u64>();
    built.map_or(true, |built| now.saturating_sub(built) >= FRESH)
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
                    Err(error) => format!("cannot build the browser image: {error}"),
                    _ => "cancelled".to_string(),
                });
            }
        }
    }
}

fn built(runtime: &str, cancelled: &dyn Fn() -> bool) -> Result<(), String> {
    let image = image();
    let label = format!("{{{{index .Config.Labels \"{BUILT}\"}}}}");
    let found = Command::new(runtime)
        .args(["image", "inspect", "--format", &label, &image])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| format!("{runtime} could not start ({error})"))?;
    let kept = found.status.success();
    if kept && !stale(&String::from_utf8_lossy(&found.stdout), now()) {
        return Ok(());
    }
    match building(runtime, &image, cancelled) {
        Err(_) if kept && !cancelled() => Ok(()),
        built => built,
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
            .map_err(|error| format!("cannot build the browser image: {error}"))?;
    }
    match waited(child, cancelled)? {
        (true, _) => Ok(()),
        (false, told) => Err(format!(
            "cannot build the browser image, which needs the internet the first time: {}",
            told.lines().last().unwrap_or_default()
        )),
    }
}

pub fn arguments(name: &str, sandboxed: &str, program: &str, user: (u32, u32)) -> Vec<String> {
    let mount = format!("type=bind,source={program},target={PROGRAM},readonly");
    let network = format!("container:{sandboxed}");
    let user = format!("{}:{}", user.0, user.1);
    let home = format!("HOME={HOME}");
    let image = image();
    [
        "run",
        "-i",
        "--rm",
        "--init",
        "--name",
        name,
        "--cap-drop",
        "ALL",
        "--security-opt",
        "no-new-privileges",
        "--pids-limit",
        PROCESSES,
        "--memory",
        MEMORY,
        "--shm-size",
        SHARED_MEMORY,
        "--user",
        &user,
        "--network",
        &network,
        "--mount",
        &mount,
        "-e",
        &home,
        &image,
        PROGRAM,
        "station",
    ]
    .map(str::to_string)
    .to_vec()
}

fn installed(running: &Path) -> Result<PathBuf, String> {
    let shown = running.to_string_lossy();
    let path = PathBuf::from(shown.strip_suffix(" (deleted)").unwrap_or(&shown));
    match path.is_file() {
        true => Ok(path),
        false => Err(format!(
            "this program is no longer at {}; open a new session",
            path.display()
        )),
    }
}

pub fn start(sandbox: &Sandbox, cancelled: &dyn Fn() -> bool) -> Result<Station, String> {
    let (runtime, sandboxed, user) = sandbox.housed()?;
    built(&runtime, cancelled)?;
    let running =
        std::env::current_exe().map_err(|error| format!("cannot find this program: {error}"))?;
    let program = installed(&running)?;
    let program = program.to_string_lossy();
    let name = format!("{sandboxed}-station");
    let mut child = Command::new(&runtime)
        .args(arguments(&name, &sandboxed, &program, user))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("{runtime} could not start ({error})"))?;
    let errors = child.stderr.take();
    let told = errors.map(|errors| thread::spawn(move || last_lines(errors)));
    Ok(Station {
        runtime,
        name,
        child,
        told,
    })
}

#[cfg(test)]
mod tests;
