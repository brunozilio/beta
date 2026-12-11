use super::followed::{Followed, feed};
use super::lock;
use local::Machine;
use sdk::ports::{Clock, Shell};
use std::sync::{Arc, Mutex};
use sys::ansi::strip;
use ui::board::{Background, Job};
use ui::live::Fed;

const LOG_LINES: usize = 400;

pub type Halted = Arc<Mutex<Vec<String>>>;

pub type Told = Arc<Mutex<Vec<(String, String)>>>;

pub struct Work {
    pub machine: Arc<Machine>,
    pub home: String,
    pub halted: Halted,
    pub told: Told,
    pub followed: Followed,
}

fn tail(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

impl Background for Work {
    fn jobs(&self) -> Vec<Job> {
        let shown = |job: sdk::ports::Job| {
            let agent = crate::app::launcher::shown(&job.command);
            Job {
                running: job.exit.is_none(),
                state: builtin::tools::state(job.exit),
                agent: agent.is_some(),
                command: agent.unwrap_or_else(|| strip(&job.command)),
                id: job.id,
            }
        };
        let jobs = self.machine.shell.jobs().into_iter();
        let unfollowed = jobs.filter(|job| !self.followed.follows(&job.id));
        unfollowed.map(shown).collect()
    }

    fn fed(&self) -> Vec<Fed> {
        let jobs = self.machine.shell.jobs();
        let feed = feed(&self.machine.files, &self.home);
        self.followed.fed(&feed, &jobs)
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

    fn stop_agent(&self, id: &str) {
        if let Some(job) = self.followed.job_of(id) {
            let _ = self.machine.shell.stop(&job);
            return;
        }
        let mut halted = lock(&self.halted);
        if !halted.iter().any(|each| each == id) {
            halted.push(id.to_string());
        }
    }

    fn tell_agent(&self, id: &str, text: &str) {
        match self.followed.task_of(id) {
            Some(task) => {
                let feed = feed(&self.machine.files, &self.home);
                let _ = feed.tell(&task, text, self.machine.clock.now_ms());
            }
            None => lock(&self.told).push((id.to_string(), text.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Work {
        Work {
            machine: Arc::new(Machine::new(Vec::new())),
            home: "/nowhere".to_string(),
            halted: Halted::default(),
            told: Told::default(),
            followed: Followed::default(),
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
    fn stopping_an_agent_marks_its_id_once() {
        let work = work();
        work.stop_agent("explore-1");
        work.stop_agent("explore-1");
        assert_eq!(*lock(&work.halted), ["explore-1"]);
    }

    #[test]
    fn what_the_person_tells_an_agent_waits_for_it_in_order() {
        let work = work();
        work.tell_agent("explore-1", "first");
        work.tell_agent("explore-1", "second");
        assert_eq!(
            *lock(&work.told),
            [
                ("explore-1".to_string(), "first".to_string()),
                ("explore-1".to_string(), "second".to_string())
            ]
        );
    }

    #[test]
    fn a_long_log_keeps_its_last_lines() {
        assert_eq!(tail("a\nb\nc", 2), "b\nc");
        assert_eq!(tail("a", 5), "a");
    }
}
