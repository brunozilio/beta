mod attach;
mod call;
mod config;
mod get;
pub mod grant;
pub mod kept;
mod listen;
mod lookup;
mod mcp;
pub mod oauth;
mod post;
mod skill;
#[cfg(test)]
mod testing;
mod veracode;
mod wire;

use grant::Grant;
use json::Value;
use oauth::Machine;
use sdk::Tool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use config::{load, service, variables};
pub use listen::{EventType, Heard, Listening, event_types, listened};
pub use mcp::union as mcp_union;
pub use veracode::Keys;
pub use wire::{Wire, fetched, offered, reach};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Rest,
    Mcp,
    Browser,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Rest => "REST",
            Kind::Mcp => "MCP",
            Kind::Browser => "BROWSER",
        }
    }
}

#[derive(Clone, Default)]
pub struct Shared(Arc<Mutex<Vec<Service>>>);

impl Shared {
    pub fn new(services: Vec<Service>) -> Self {
        Shared(Arc::new(Mutex::new(services)))
    }

    pub fn held(&self) -> MutexGuard<'_, Vec<Service>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    pub name: String,
    pub kind: Kind,
    pub url: String,
    pub about: String,
    pub headers: Result<Vec<(String, String)>, String>,
    pub keys: Option<Keys>,
    pub signs_in: bool,
    pub header: String,
    pub grant: Option<Grant>,
    pub machine: Option<Machine>,
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn tools(services: &Shared) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(get::ConnectorGet {
            services: services.clone(),
            approved: skill::Approved::default(),
        }),
        Box::new(post::ConnectorPost {
            services: services.clone(),
        }),
        Box::new(call::ConnectorCall {
            services: services.clone(),
        }),
        Box::new(attach::ConnectorAttach {
            services: services.clone(),
        }),
    ]
}
