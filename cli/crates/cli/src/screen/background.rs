use super::followed::{Followed, feed};
use super::lock;
use local::Machine;
use sdk::ports::{Clock, Shell};
use std::sync::{Arc, Mutex};
use toolbox::ansi::strip;
use ui::board::{Background, Job};
use ui::live::Fed;

const LOG_LINES: usize = 400;

pub type Halted = Arc<Mutex<Vec<String>>>;

pub type Told = Arc<Mutex<Vec<(String, String)>>>;

pub type Noted = Box<dyn Fn(&str, &[(&str, &str)]) + Send + Sync>;

pub struct Work {
    pub machine: Arc<Machine>,
    pub home: String,
    pub halted: Halted,
    pub told: Told,
    pub followed: Followed,
    pub noted: Noted,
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
        (self.noted)("job stop", &[("job", id)]);
        self.machine.shell.stop(id).map(|_| ())
    }

    fn stop_agent(&self, id: &str) {
        (self.noted)("agent stop", &[("thread", id)]);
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
        (self.noted)("agent tell", &[("thread", id)]);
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
mod tests;
