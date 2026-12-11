use super::lock;
use crate::app::launcher;
use harness::{Fed as Wire, Feed};
use sdk::ports::{Files, Job};
use std::sync::Mutex;
use ui::live::{End, Fed};

struct Agent {
    task: String,
    job: String,
    id: Option<String>,
    seen: usize,
    ended: bool,
}

#[derive(Default)]
pub struct Followed {
    agents: Mutex<Vec<Agent>>,
}

fn converted(wire: Wire) -> Fed {
    match wire {
        Wire::Start {
            id,
            agent,
            label,
            prompt,
        } => Fed::Start {
            id,
            agent,
            label,
            prompt,
        },
        Wire::Step { id, step, tokens } => Fed::Step { id, step, tokens },
        Wire::Text { id, text } => Fed::Text { id, text },
        Wire::Result { id, ok, text } => Fed::Result { id, ok, text },
        Wire::Done { id, ok } => Fed::Done {
            id,
            end: if ok { End::Done } else { End::Failed },
        },
    }
}

impl Followed {
    pub fn fed(&self, feed: &Feed, jobs: &[Job]) -> Vec<Fed> {
        let mut agents = lock(&self.agents);
        for job in jobs {
            let Some(task) = launcher::task(&job.command) else {
                continue;
            };
            if !agents.iter().any(|agent| agent.job == job.id) {
                agents.push(Agent {
                    task: task.to_string(),
                    job: job.id.clone(),
                    id: None,
                    seen: 0,
                    ended: false,
                });
            }
        }
        let mut fed = Vec::new();
        for agent in agents.iter_mut().filter(|agent| !agent.ended) {
            fed.extend(news(feed, agent));
            let exited = jobs
                .iter()
                .any(|job| job.id == agent.job && job.exit.is_some());
            if exited && !agent.ended {
                agent.ended = true;
                if let Some(id) = agent.id.clone() {
                    fed.push(Fed::Done {
                        id,
                        end: End::Stopped,
                    });
                }
            }
        }
        fed
    }

    pub fn task_of(&self, id: &str) -> Option<String> {
        let agents = lock(&self.agents);
        let found = agents.iter().find(|agent| agent.id.as_deref() == Some(id));
        found.map(|agent| agent.task.clone())
    }

    pub fn job_of(&self, id: &str) -> Option<String> {
        let agents = lock(&self.agents);
        let found = agents.iter().find(|agent| agent.id.as_deref() == Some(id));
        found.map(|agent| agent.job.clone())
    }

    pub fn follows(&self, job: &str) -> bool {
        let agents = lock(&self.agents);
        agents
            .iter()
            .any(|agent| agent.job == job && agent.id.is_some())
    }
}

fn news(feed: &Feed, agent: &mut Agent) -> Vec<Fed> {
    let read = feed.read(&agent.task);
    let fresh: Vec<Wire> = read.into_iter().skip(agent.seen).collect();
    agent.seen += fresh.len();
    let mut fed = Vec::new();
    for wire in fresh {
        match &wire {
            Wire::Start { id, .. } => agent.id = Some(id.clone()),
            Wire::Done { .. } => agent.ended = true,
            _ => {}
        }
        fed.push(converted(wire));
    }
    fed
}

pub fn feed<'a>(files: &'a dyn Files, home: &'a str) -> Feed<'a> {
    Feed { files, home }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::Show;
    use testkit::Memory;

    fn job(exit: Option<i32>) -> Job {
        Job {
            id: "bg_1".to_string(),
            command: "BETA_HOME='/h' exec '/beta' agent-run scout-1-s1".to_string(),
            exit,
        }
    }

    #[test]
    fn a_background_agent_is_followed_from_its_feed_once_and_ends_when_its_process_does() {
        let disk = Memory::default();
        let feed = feed(&disk, "/h");
        let args = json::Value::Null;
        let start = Show::AgentStart {
            id: "scout-1",
            agent: "scout",
            label: "Look",
            args: &args,
        };
        feed.record("scout-1-s1", &start).unwrap();
        let followed = Followed::default();
        let first = followed.fed(&feed, &[job(None)]);
        assert!(matches!(first.as_slice(), [Fed::Start { id, .. }] if id == "scout-1"));
        assert!(followed.fed(&feed, &[job(None)]).is_empty());
        assert!(followed.follows("bg_1"));
        assert_eq!(followed.task_of("scout-1").as_deref(), Some("scout-1-s1"));
        assert_eq!(followed.job_of("scout-1").as_deref(), Some("bg_1"));
        assert_eq!(
            followed.fed(&feed, &[job(Some(-1))]),
            [Fed::Done {
                id: "scout-1".to_string(),
                end: End::Stopped
            }]
        );
        assert!(followed.fed(&feed, &[job(Some(-1))]).is_empty());
    }
}
