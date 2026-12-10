use super::lock;
use local::Machine;
use sdk::ports::Shell;
use std::sync::{Arc, Mutex};
use sys::ansi::strip;
use ui::board::{Background, Job};

const LOG_LINES: usize = 400;

pub type Halted = Arc<Mutex<Vec<String>>>;

pub struct Work {
    pub machine: Arc<Machine>,
    pub halted: Halted,
}

fn tail(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

impl Background for Work {
    fn jobs(&self) -> Vec<Job> {
        let shown = |job: sdk::ports::Job| Job {
            running: job.exit.is_none(),
            state: builtin::tools::state(job.exit),
            command: strip(&job.command),
            id: job.id,
        };
        self.machine.shell.jobs().into_iter().map(shown).collect()
    }

    fn log(&self, id: &str) -> String {
        match self.machine.shell.log(id) {
            Ok(log) => tail(&strip(&log), LOG_LINES),
            Err(problem) => problem,
        }
    }

    fn stop_job(&self, id: &str) -> Result<(), String> {
        self.machine.shell.stop(id).map(|_| ())
    }

    fn stop_agent(&self, label: &str) {
        let mut halted = lock(&self.halted);
        if !halted.iter().any(|each| each == label) {
            halted.push(label.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Work {
        Work {
            machine: Arc::new(Machine::new(Vec::new())),
            halted: Halted::default(),
        }
    }

    #[test]
    fn a_background_command_is_listed_with_its_log_and_stops() {
        let work = work();
        let id = work
            .machine
            .shell
            .start("echo ready; sleep 30", "/")
            .unwrap();
        let mut log = String::new();
        for _ in 0..200 {
            log = work.log(&id);
            if log.contains("ready") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(log, "ready");
        assert!(work.jobs()[0].running);
        work.stop_job(&id).unwrap();
        let stopped = &work.jobs()[0];
        assert!(!stopped.running);
        assert_eq!(stopped.state, builtin::tools::state(Some(-1)));
    }

    #[test]
    fn stopping_an_agent_marks_its_label_once() {
        let work = work();
        work.stop_agent("Look");
        work.stop_agent("Look");
        assert_eq!(*lock(&work.halted), ["Look"]);
    }

    #[test]
    fn a_long_log_keeps_its_last_lines() {
        assert_eq!(tail("a\nb\nc", 2), "b\nc");
        assert_eq!(tail("a", 5), "a");
    }
}
