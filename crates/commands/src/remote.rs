#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub title: String,
    pub workspace: String,
    pub model: String,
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
}
