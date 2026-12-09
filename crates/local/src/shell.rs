use sdk::ports::{self, Output};
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const LIMIT: u64 = 1_000_000;
const POLL: Duration = Duration::from_millis(10);
const MERGE: &str = "exec 2>&1; eval \"$1\"";

pub struct Shell;

fn spawn(command: &str, folder: &str) -> Result<Child, String> {
    if command.trim().is_empty() || command.contains('\0') {
        return Err("the command is empty or has a NUL byte; give a command line".to_string());
    }
    if !Path::new(folder).is_dir() {
        return Err(format!(
            "{folder} is not a folder; run the command in an existing folder"
        ));
    }
    Command::new("sh")
        .args(["-c", MERGE, "sh", command])
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|error| format!("could not start sh: {error}; check that sh is installed"))
}

pub(crate) fn kill_group(child: &mut Child) {
    let group = format!("-{}", child.id());
    let _ = Command::new("kill")
        .args(["-KILL", "--", &group])
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
}

fn collect(child: &mut Child) -> Result<thread::JoinHandle<Vec<u8>>, String> {
    let mut pipe = child
        .stdout
        .take()
        .ok_or("the command output could not be read; try again")?;
    Ok(thread::spawn(move || {
        let mut text = Vec::new();
        let _ = (&mut pipe).take(LIMIT).read_to_end(&mut text);
        let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        text
    }))
}

fn wait(child: &mut Child, timeout_ms: u64) -> Option<i32> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.code().unwrap_or(-1)),
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            _ => return None,
        }
    }
}

impl ports::Shell for Shell {
    fn run(&self, command: &str, folder: &str, timeout_ms: u64) -> Result<Output, String> {
        let mut child = spawn(command, folder)?;
        let reader = collect(&mut child)?;
        let status = wait(&mut child, timeout_ms);
        if status.is_none() {
            kill_group(&mut child);
            let _ = child.wait();
        }
        let text = reader.join().unwrap_or_default();
        match status {
            Some(status) => Ok(Output {
                status,
                text: String::from_utf8_lossy(&text).into_owned(),
            }),
            None => Err(format!(
                "the command timed out after {timeout_ms} ms and was killed; raise the timeout or run something shorter"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use ports::Shell as _;

    #[test]
    fn output_combines_stdout_and_stderr_in_the_given_folder() {
        let folder = Folder::new("shell-output");
        let out = Shell
            .run("pwd; echo out; echo err >&2", &folder.text(), 5000)
            .unwrap();
        assert_eq!(out.status, 0);
        assert!(out.text.contains("out\nerr\n"));
        let shown = out.text.lines().next().unwrap_or("");
        assert!(shown.ends_with(folder.text().rsplit('/').next().unwrap_or("?")));
    }

    #[test]
    fn the_exit_status_is_returned_not_turned_into_an_error() {
        let folder = Folder::new("shell-status");
        assert_eq!(Shell.run("exit 3", &folder.text(), 5000).unwrap().status, 3);
    }

    #[test]
    fn a_command_with_quotes_is_run_as_given() {
        let folder = Folder::new("shell-quotes");
        let out = Shell
            .run("echo \"a 'b' $((1+2))\"", &folder.text(), 5000)
            .unwrap();
        assert_eq!(out.text, "a 'b' 3\n");
    }

    #[test]
    fn a_slow_command_is_killed_with_its_children_and_the_error_says_when() {
        let folder = Folder::new("shell-timeout");
        let started = Instant::now();
        let error = Shell
            .run("sleep 30 & sleep 30", &folder.text(), 300)
            .unwrap_err();
        assert!(error.contains("timed out after 300 ms"));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_missing_folder_or_empty_command_is_refused() {
        let folder = Folder::new("shell-bad");
        assert!(Shell.run("echo x", &folder.join("nope"), 1000).is_err());
        assert!(Shell.run("  ", &folder.text(), 1000).is_err());
    }
}
