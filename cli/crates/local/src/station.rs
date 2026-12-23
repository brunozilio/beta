use std::io::Write;
use std::process::{Child, Command, Stdio};

use crate::sandbox::Sandbox;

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
    format!("{}-station", sys::brand::name())
}

fn built(runtime: &str) -> Result<(), String> {
    let image = image();
    let found = Command::new(runtime)
        .args(["image", "inspect", &image])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| format!("{runtime} could not start ({error})"))?;
    if found.success() {
        return Ok(());
    }
    let mut child = Command::new(runtime)
        .args(["build", "-t", &image, "-"])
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
    let output = child
        .wait_with_output()
        .map_err(|error| format!("cannot build the browser image: {error}"))?;
    match output.status.success() {
        true => Ok(()),
        false => Err(format!(
            "cannot build the browser image, which needs the internet the first time: {}",
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .last()
                .unwrap_or_default()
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

pub fn start(sandbox: &Sandbox) -> Result<Station, String> {
    let (runtime, sandboxed, user) = sandbox.housed()?;
    built(&runtime)?;
    let program =
        std::env::current_exe().map_err(|error| format!("cannot find this program: {error}"))?;
    let program = program.to_string_lossy();
    let name = format!("{sandboxed}-station");
    let child = Command::new(&runtime)
        .args(arguments(&name, &sandboxed, &program, user))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{runtime} could not start ({error})"))?;
    Ok(Station {
        runtime,
        name,
        child,
    })
}

#[cfg(test)]
mod tests;
