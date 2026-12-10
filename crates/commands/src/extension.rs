#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    pub role: String,
    pub folder: String,
    pub browsers: Vec<String>,
    pub paused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chromium {
    pub name: String,
    pub default: bool,
}

pub trait Extension {
    fn connected(&self) -> Result<Vec<String>, String>;

    fn status(&self) -> Result<String, String>;

    fn overview(&self) -> Result<Overview, String>;

    fn offered(&self) -> bool;

    fn disconnect(&self) -> Result<(), String>;

    fn reconnect(&self) -> Result<(), String>;

    fn folder(&self) -> Result<String, String>;

    fn installed(&self) -> Vec<Chromium>;

    fn open(&self, chromium: &Chromium) -> Result<(), String>;

    fn copy(&self, text: &str) -> bool;
}
