use builtin::agents::choices::Role;
use sdk::{Config, Ctx};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plugged {
    pub name: String,
    pub version: String,
    pub description: String,
    pub offers: Vec<String>,
    pub problem: Option<String>,
}

pub trait Plugins: Send + Sync {
    fn installed(&self) -> Vec<Plugged>;

    fn install(&self, from: &str) -> Result<Plugged, String>;

    fn remove(&self, name: &str) -> Result<(), String>;

    fn update(&self, name: &str) -> Result<Plugged, String> {
        Err(format!(
            "this program cannot update {name}; remove it and install it again"
        ))
    }

    fn models(&self) -> Vec<Role> {
        Vec::new()
    }

    fn sign_in(&self, provider: &str, _ctx: &Ctx) -> Result<Config, String> {
        Err(format!(
            "{provider} connects with an API key; there is no sign-in"
        ))
    }
}
