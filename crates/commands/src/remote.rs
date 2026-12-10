#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub title: String,
    pub workspace: String,
    pub model: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Running {
    pub id: String,
    pub title: String,
    pub state: String,
}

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
        Err("this screen cannot open a session the daemon runs".to_string())
    }
}
