#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plugged {
    pub name: String,
    pub version: String,
    pub description: String,
    pub offers: Vec<String>,
    pub problem: Option<String>,
}

pub trait Plugins {
    fn installed(&self) -> Vec<Plugged>;

    fn install(&self, from: &str) -> Result<Plugged, String>;

    fn remove(&self, name: &str) -> Result<(), String>;
}
