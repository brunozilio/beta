use json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub reasoning: bool,
    pub adaptive_thinking: bool,
    pub max_output_tokens: Option<u64>,
    pub auto_compact_token_limit: Option<u64>,
    pub effective_context_window_percent: Option<u64>,
    pub reasoning_levels: Vec<String>,
    pub endpoints: Vec<String>,
    pub bytes: Option<u64>,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    pub label: String,
    pub provider: String,
    pub window: Option<u64>,
    pub capabilities: Option<Capabilities>,
}

impl Model {
    pub fn new(provider: &str, id: &str, label: &str) -> Self {
        Model {
            id: format!("{provider}:{id}"),
            label: label.to_string(),
            provider: provider.to_string(),
            window: None,
            capabilities: None,
        }
    }

    pub fn bare_id(&self) -> &str {
        self.id.rsplit(':').next().unwrap_or(&self.id)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: String,
    pub account_id: String,
    pub expires_at: Option<String>,
    pub email: Option<String>,
    pub subject: Option<String>,
    pub client: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Config {
    pub api_key: String,
    pub base_url: String,
    pub method: String,
    pub auth: Option<Tokens>,
}

impl Config {
    pub fn keyed(&self) -> bool {
        !self.api_key.trim().is_empty()
    }

    pub fn account(&self) -> &str {
        self.auth
            .as_ref()
            .map_or("", |auth| auth.account_id.as_str())
    }

    pub fn access_token(&self) -> &str {
        self.auth
            .as_ref()
            .map_or("", |auth| auth.access_token.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub id: String,
    pub label: String,
    pub used_percent: f64,
    pub resets_at: Option<String>,
    pub starts_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub plan: Option<String>,
    pub windows: Vec<Window>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    pub models: Vec<Model>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    Answering,
    Running,
    Starting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Local {
    pub key: String,
    pub name: String,
    pub detail: String,
    pub state: String,
    pub reason: Option<String>,
    pub received: u64,
    pub total: Option<u64>,
    pub bytes: Option<u64>,
    pub run: Option<Run>,
}
