use sdk::Message;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub title: String,
    pub workspace: String,
    pub model: String,
    pub mode: String,
    pub context: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    pub link: String,
    pub address: String,
}

pub trait Remote {
    fn start(&self, session: &str, messages: &[Message], status: Status)
    -> Result<Pairing, String>;

    fn leave(&self);

    fn stop(&self) -> Result<(), String>;

    fn linked(&self) -> bool;

    fn headless(&self) -> bool;

    fn said(&self, text: &str);

    fn busy(&self, busy: bool);

    fn status(&self, status: Status);
}
