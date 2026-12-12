use crate::jobs::Jobs;
use crate::process::Opened;
use sdk::ports::{self, Job, Output, Progress, Watch};
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const LIMIT: usize = 1_000_000;
const CHUNK: usize = 4096;
const REPORT: Duration = Duration::from_millis(100);
const POLL: Duration = Duration::from_millis(10);
const MERGE: &str = "exec 2>&1; eval \"$1\"";
const KEEP: &str = "eval \"$1\"";
const STOPPED: i32 = 130;

enum Ended {
    Exited(i32),
    Stopped,
    TimedOut,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Streams {
    Merged,
    Talking,
}

#[derive(Default)]
pub struct Shell {
    jobs: Jobs,
    environment: Vec<(String, String)>,
}

impl Shell {
    pub fn new(environment: Vec<(String, String)>) -> Shell {
        Shell {
            jobs: Jobs::default(),
            environment,
        }
    }

    fn spawn(
        &self,
        command: &str,
        folder: &str,
        env: &[(&str, &str)],
        streams: Streams,
    ) -> Result<Child, String> {
        if command.trim().is_empty() || command.contains('\0') {
            return Err("the command is empty or has a NUL byte; give a command line".to_string());
        }
        if !Path::new(folder).is_dir() {
            return Err(format!(
                "{folder} is not a folder; run the command in an existing folder"
            ));
        }
        let (script, stdin) = match streams {
            Streams::Merged => (MERGE, Stdio::null()),
            Streams::Talking => (KEEP, Stdio::piped()),
        };
        Command::new("/bin/sh")
            .args(["-c", script, "sh", command])
            .current_dir(folder)
            .env_clear()
            .envs(self.environment.iter().cloned())
            .envs(env.iter().copied())
            .stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|error| format!("could not start sh: {error}; check that sh is installed"))
    }
}

pub(crate) fn kill_group(child: &mut Child) {
    let group = format!("-{}", child.id());
    let _ = Command::new("kill")
        .args(["-KILL", "--", &group])
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
}

type Heard = Arc<Mutex<Vec<u8>>>;

fn held(heard: &Heard) -> MutexGuard<'_, Vec<u8>> {
    heard.lock().unwrap_or_else(PoisonError::into_inner)
}

fn collect(child: &mut Child) -> Result<(Heard, thread::JoinHandle<()>), String> {
    let mut pipe = child
        .stdout
        .take()
        .ok_or("the command output could not be read; try again")?;
    let heard = Heard::default();
    let kept = Arc::clone(&heard);
    let reader = thread::spawn(move || {
        let mut chunk = [0_u8; CHUNK];
        while let Ok(count @ 1..) = pipe.read(&mut chunk) {
            let mut text = held(&kept);
            let room = LIMIT.saturating_sub(text.len());
            text.extend_from_slice(&chunk[..count.min(room)]);
        }
    });
    Ok((heard, reader))
}

struct Teller<'a> {
    watch: &'a Watch<'a>,
    told: usize,
    at: Instant,
}

impl Teller<'_> {
    fn tell(&mut self, heard: &Heard) {
        if self.at.elapsed() < REPORT {
            return;
        }
        let text = held(heard);
        if text.len() == self.told {
            return;
        }
        self.told = text.len();
        self.at = Instant::now();
        let shown = String::from_utf8_lossy(&text).into_owned();
        drop(text);
        (self.watch.printed)(&shown);
    }
}

fn wait(child: &mut Child, timeout_ms: u64, watch: &Watch, heard: &Heard) -> Ended {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut teller = Teller {
        watch,
        told: 0,
        at: Instant::now(),
    };
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ended::Exited(status.code().unwrap_or(-1)),
            Ok(None) if (watch.stop)() => return Ended::Stopped,
            Ok(None) if Instant::now() < deadline => {
                teller.tell(heard);
                thread::sleep(POLL);
            }
            _ => return Ended::TimedOut,
        }
    }
}

impl Shell {
    fn execute(
        &self,
        (command, folder, env): (&str, &str, &[(&str, &str)]),
        timeout_ms: u64,
        watch: &Watch,
    ) -> Result<Output, String> {
        let mut child = self.spawn(command, folder, env, Streams::Merged)?;
        let (heard, reader) = collect(&mut child)?;
        let ended = wait(&mut child, timeout_ms, watch, &heard);
        if !matches!(ended, Ended::Exited(_)) {
            kill_group(&mut child);
            let _ = child.wait();
        }
        let _ = reader.join();
        let text = String::from_utf8_lossy(&held(&heard)).into_owned();
        match ended {
            Ended::Exited(status) => Ok(Output { status, text }),
            Ended::Stopped => Ok(Output {
                status: STOPPED,
                text,
            }),
            Ended::TimedOut => Err(timed_out(timeout_ms, &text)),
        }
    }
}

fn timed_out(timeout_ms: u64, text: &str) -> String {
    let said = format!(
        "the command timed out after {timeout_ms} ms and was killed; raise the timeout or run something shorter"
    );
    if text.trim().is_empty() {
        return said;
    }
    format!("{said}; it printed this before:\n{text}")
}

impl ports::Shell for Shell {
    fn run_with(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
    ) -> Result<Output, String> {
        let watch = Watch {
            stop: &|| false,
            printed: &|_| {},
        };
        self.execute((command, folder, env), timeout_ms, &watch)
    }

    fn run_watched(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        watch: &Watch,
    ) -> Result<Output, String> {
        self.execute((command, folder, &[]), timeout_ms, watch)
    }

    fn start(&self, command: &str, folder: &str) -> Result<String, String> {
        self.start_with(command, folder, &[])
    }

    fn start_with(
        &self,
        command: &str,
        folder: &str,
        env: &[(&str, &str)],
    ) -> Result<String, String> {
        self.jobs
            .add(command, self.spawn(command, folder, env, Streams::Merged)?)
    }

    fn read(&self, id: &str) -> Result<Progress, String> {
        self.jobs.read(id)
    }

    fn stop(&self, id: &str) -> Result<Progress, String> {
        self.jobs.stop(id)
    }

    fn log(&self, id: &str) -> Result<String, String> {
        self.jobs.log(id)
    }

    fn keep(&self, text: &str) -> Option<String> {
        crate::kept::keep(text)
    }

    fn jobs(&self) -> Vec<Job> {
        self.jobs.list()
    }

    fn open(&self, command: &str, folder: &str) -> Result<Box<dyn ports::Process>, String> {
        let child = self.spawn(command, folder, &[], Streams::Talking)?;
        Ok(Box::new(Opened::new(child)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use ports::Shell as _;

    #[test]
    fn what_a_command_prints_is_told_before_it_ends() {
        let folder = Folder::new("shell-watch");
        let told = Mutex::new(Vec::new());
        let printed = |text: &str| told.lock().unwrap().push(text.to_string());
        let watch = Watch {
            stop: &|| false,
            printed: &printed,
        };
        let out = Shell::default()
            .run_watched(
                "echo one; sleep 1; echo two",
                &folder.text(),
                10_000,
                &watch,
            )
            .unwrap();
        assert_eq!(out.text, "one\ntwo\n");
        let told = told.lock().unwrap();
        assert!(told.iter().any(|text| text == "one\n"), "{told:?}");
    }

    #[test]
    fn a_command_stops_when_asked_and_keeps_what_it_printed() {
        let folder = Folder::new("shell-stop");
        let started = Instant::now();
        let stop = || started.elapsed() > Duration::from_millis(300);
        let watch = Watch {
            stop: &stop,
            printed: &|_| {},
        };
        let out = Shell::default()
            .run_watched("echo started; sleep 30", &folder.text(), 60_000, &watch)
            .unwrap();
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(out.status, STOPPED);
        assert_eq!(out.text, "started\n");
    }

    #[test]
    fn output_combines_stdout_and_stderr_in_the_given_folder() {
        let folder = Folder::new("shell-output");
        let out = Shell::default()
            .run("pwd; echo out; echo err >&2", &folder.text(), 5000)
            .unwrap();
        assert_eq!(out.status, 0);
        assert!(out.text.contains("out\nerr\n"));
        let shown = out.text.lines().next().unwrap_or("");
        assert!(shown.ends_with(folder.text().rsplit('/').next().unwrap_or("?")));
    }

    #[test]
    fn a_variable_reaches_the_command_as_given_without_being_quoted_into_it() {
        let folder = Folder::new("shell-env");
        let given = [("BETA_HOOK_EVENT", "/tmp/it's here.json")];
        let out = Shell::default()
            .run_with(
                "printf %s \"$BETA_HOOK_EVENT\"",
                &folder.text(),
                5000,
                &given,
            )
            .unwrap();
        assert_eq!(out.text, "/tmp/it's here.json");
    }

    #[test]
    fn a_command_gets_only_the_environment_it_was_given() {
        let folder = Folder::new("shell-cleared");
        let given = vec![("BETA_KEPT".to_string(), "yes".to_string())];
        let shell = Shell::new(given);
        let line = "printf '%s/%s' \"$BETA_KEPT\" \"${HOME:-none}\"";
        let out = shell.run(line, &folder.text(), 5000).unwrap();
        assert_eq!(out.text, "yes/none");
        let id = shell.start(line, &folder.text()).unwrap();
        assert_eq!(settled(&shell, &id).text, "yes/none");
    }

    #[test]
    fn a_background_command_can_be_handed_variables_outside_its_command_line() {
        let folder = Folder::new("shell-start-env");
        let shell = Shell::default();
        let given = [("BETA_SECRET", "it's kept")];
        let line = "printf %s \"$BETA_SECRET\"";
        let id = shell.start_with(line, &folder.text(), &given).unwrap();
        assert_eq!(settled(&shell, &id).text, "it's kept");
        assert!(!shell.jobs()[0].command.contains("kept"));
    }

    #[test]
    fn the_exit_status_is_returned_not_turned_into_an_error() {
        let folder = Folder::new("shell-status");
        assert_eq!(
            Shell::default()
                .run("exit 3", &folder.text(), 5000)
                .unwrap()
                .status,
            3
        );
    }

    #[test]
    fn a_command_with_quotes_is_run_as_given() {
        let folder = Folder::new("shell-quotes");
        let out = Shell::default()
            .run("echo \"a 'b' $((1+2))\"", &folder.text(), 5000)
            .unwrap();
        assert_eq!(out.text, "a 'b' 3\n");
    }

    #[test]
    fn a_slow_command_is_killed_with_its_children_and_the_error_says_when() {
        let folder = Folder::new("shell-timeout");
        let started = Instant::now();
        let error = Shell::default()
            .run("sleep 30 & sleep 30", &folder.text(), 300)
            .unwrap_err();
        assert!(error.contains("timed out after 300 ms"));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_timed_out_command_still_shows_what_it_printed() {
        let folder = Folder::new("shell-timeout-printed");
        let error = Shell::default()
            .run("echo started; sleep 30", &folder.text(), 300)
            .unwrap_err();
        assert!(error.contains("timed out after 300 ms"));
        assert!(error.ends_with("it printed this before:\nstarted\n"));
    }

    #[test]
    fn a_missing_folder_or_empty_command_is_refused() {
        let folder = Folder::new("shell-bad");
        assert!(
            Shell::default()
                .run("echo x", &folder.join("nope"), 1000)
                .is_err()
        );
        assert!(Shell::default().run("  ", &folder.text(), 1000).is_err());
    }

    fn settled(shell: &Shell, id: &str) -> sdk::ports::Progress {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut text = String::new();
        loop {
            let progress = shell.read(id).unwrap();
            text.push_str(&progress.text);
            if progress.exit.is_some() || Instant::now() > deadline {
                let rest = shell.read(id).unwrap().text;
                text.push_str(&rest);
                return sdk::ports::Progress {
                    text,
                    exit: progress.exit,
                };
            }
            thread::sleep(POLL);
        }
    }

    #[test]
    fn a_background_command_runs_without_waiting_and_reports_its_exit() {
        let folder = Folder::new("shell-background");
        let shell = Shell::default();
        let started = Instant::now();
        let id = shell
            .start("echo ready; sleep 0.2; exit 4", &folder.text())
            .unwrap();
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(id, "bg_1");
        let done = settled(&shell, &id);
        assert!(done.text.contains("ready"));
        assert_eq!(done.exit, Some(4));
        assert_eq!(shell.read(&id).unwrap().text, "");
        assert!(shell.log(&id).unwrap().contains("ready"));
        assert_eq!(shell.jobs()[0].command, "echo ready; sleep 0.2; exit 4");
    }

    #[test]
    fn a_background_command_is_stopped_with_its_children() {
        let folder = Folder::new("shell-stop");
        let shell = Shell::default();
        let id = shell.start("sleep 30 & sleep 30", &folder.text()).unwrap();
        assert_eq!(shell.jobs()[0].exit, None);
        let started = Instant::now();
        assert!(shell.stop(&id).unwrap().exit.is_some());
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(shell.jobs()[0].exit.is_some());
    }

    #[test]
    fn an_unknown_job_or_a_bad_start_says_what_to_do() {
        let folder = Folder::new("shell-unknown");
        let shell = Shell::default();
        assert!(
            shell
                .read("bg_9")
                .unwrap_err()
                .contains("run_in_background")
        );
        assert!(shell.stop("bg_9").is_err());
        assert!(shell.log("bg_9").is_err());
        assert!(shell.start(" ", &folder.text()).is_err());
        assert!(shell.start("true", &folder.join("nope")).is_err());
        assert!(shell.jobs().is_empty());
    }
}
