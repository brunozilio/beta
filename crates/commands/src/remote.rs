#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub session: String,
    pub title: String,
    pub workspace: String,
    pub model: String,
    pub said: String,
    pub outcome: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handoff<'a> {
    pub workspace: &'a str,
    pub resume: &'a str,
    pub prompt: &'a str,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Running {
    pub id: String,
    pub title: String,
    pub state: String,
}

const ELSEWHERE: &str = "this screen cannot reach the sessions the background service runs";

pub trait Remote {
    fn start(&self, session: &str, status: Status) -> Result<String, String>;

    fn watchers(&self) -> usize;

    fn leave(&self);

    fn stop(&self) -> Result<(), String>;

    fn linked(&self) -> bool;

    fn paired(&self) -> bool;

    fn headless(&self) -> bool;

    fn busy(&self, busy: bool);

    fn status(&self, status: Status);

    fn sessions(&self) -> Vec<Running> {
        Vec::new()
    }

    fn wake(&self) -> Result<(), String> {
        Ok(())
    }

    fn view(&self, _workspace: &str, _session: &str) -> Result<(), String> {
        Err(ELSEWHERE.to_string())
    }

    fn background(&self, _handoff: &Handoff) -> Result<(), String> {
        Err(ELSEWHERE.to_string())
    }

    fn fleet(&self, _status: Status) -> Result<(), String> {
        Err(ELSEWHERE.to_string())
    }
}
