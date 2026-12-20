use std::io::{self, BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use json::Value;

use super::route::Route;
use super::viewer::Viewer;
use crate::files;
use crate::line;
use crate::value::{kind, text};

pub const LINK: &str = "link";
const LONGEST_SOCKET: usize = 30;
const LEAVING: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(20);
const OPTIONS: [&str; 5] = [
    "ControlMaster=auto",
    "ControlPersist=60",
    "ServerAliveInterval=5",
    "ServerAliveCountMax=3",
    "ConnectTimeout=10",
];

pub fn folder_variable() -> String {
    sys::brand::variable("LINK_FOLDER")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Far {
    pub home: PathBuf,
    pub destination: String,
    pub identity: Option<String>,
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrived {
    pub root: String,
    pub trusted: bool,
}

struct Ssh {
    child: Option<Child>,
    input: Mutex<Option<ChildStdin>>,
}

impl Route for Ssh {
    fn send(&self, text: &str) -> io::Result<()> {
        let mut input = self.input.lock().unwrap_or_else(PoisonError::into_inner);
        match input.as_mut() {
            Some(input) => line::send(input, text),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }

    fn close(&self) {
        drop(
            self.input
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
        );
    }
}

impl Drop for Ssh {
    fn drop(&mut self) {
        self.close();
        let Some(mut child) = self.child.take() else {
            return;
        };
        thread::spawn(move || {
            let start = Instant::now();
            while matches!(child.try_wait(), Ok(None)) && start.elapsed() < LEAVING {
                thread::sleep(POLL);
            }
            let _ = child.kill();
            let _ = child.wait();
        });
    }
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

impl Far {
    fn command(&self) -> String {
        let name = sys::brand::name();
        let run = format!(
            "exec env PATH=\"$PATH:$HOME/.local/bin:/usr/local/bin\" {name} {} {LINK}",
            crate::process::DAEMON
        );
        format!(
            "exec env {}={} \"$SHELL\" -lc {}",
            folder_variable(),
            quoted(&self.folder),
            quoted(&run)
        )
    }

    fn arguments(&self, asking: bool) -> Vec<String> {
        let mut arguments = vec!["-T".to_string()];
        let mut option = |text: String| arguments.extend(["-o".to_string(), text]);
        let shared = self.home.as_os_str().len() <= LONGEST_SOCKET;
        for each in OPTIONS
            .iter()
            .filter(|each| shared || !each.starts_with("Control"))
        {
            option((*each).to_string());
        }
        if shared {
            let socket = files::folder(&self.home).join("ssh-%C");
            option(format!("ControlPath={}", socket.display()));
        }
        if !asking {
            option("BatchMode=yes".to_string());
        }
        if let Some(identity) = &self.identity {
            arguments.extend(["-i".to_string(), identity.clone()]);
        }
        arguments.extend(["--".to_string(), self.destination.clone(), self.command()]);
        arguments
    }

    pub fn connect(&self, asking: bool) -> Result<(Viewer, Arrived), String> {
        let mut child = Command::new("ssh")
            .args(self.arguments(asking))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(match asking {
                true => Stdio::inherit(),
                false => Stdio::null(),
            })
            .spawn()
            .map_err(|e| format!("cannot run ssh: {e}"))?;
        let input = child.stdin.take();
        let output = child.stdout.take();
        let route = Ssh {
            child: Some(child),
            input: Mutex::new(input),
        };
        let output = output.ok_or("cannot read what ssh answers")?;
        let mut reader = BufReader::new(output);
        let arrived = self.arrived(&mut reader)?;
        Ok((Viewer::over(Box::new(route), reader), arrived))
    }

    fn arrived(&self, reader: &mut BufReader<ChildStdout>) -> Result<Arrived, String> {
        for line in reader.lines().map_while(Result::ok) {
            let value = json::parse(&line).unwrap_or(Value::Null);
            match kind(&value) {
                "linked" => {
                    return Ok(Arrived {
                        root: text(&value, "root").to_string(),
                        trusted: value.get("trusted") == Some(&Value::Bool(true)),
                    });
                }
                "error" => return Err(text(&value, "text").to_string()),
                _ => {}
            }
        }
        Err(format!(
            "could not reach {}: check that ssh opens it and that {} is installed and up to date there",
            self.destination,
            sys::brand::name()
        ))
    }
}

#[cfg(test)]
mod tests;
