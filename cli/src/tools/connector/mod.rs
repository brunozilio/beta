mod attach;
mod call;
mod config;
mod get;
pub mod grant;
pub mod granted;
pub mod kept;
mod listen;
mod lookup;
mod mcp;
pub mod oauth;
mod post;
mod skill;
#[cfg(test)]
mod testing;
mod wire;

use grant::Grant;
use granted::Grants;
use json::Value;
use oauth::Machine;
use sdk::Tool;
use signing::Signer;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use config::{load, routable, service, variables};
pub use listen::{EventType, Heard, Listening, event_types, listened};
pub use mcp::union as mcp_union;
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
pub struct Shared {
    services: Arc<Mutex<Vec<Service>>>,
    signers: Arc<Vec<Arc<dyn Signer>>>,
    grants: Arc<Grants>,
    lent: Arc<Mutex<Vec<String>>>,
}

impl Shared {
    pub fn new(services: Vec<Service>) -> Self {
        Shared {
            services: Arc::new(Mutex::new(services)),
            ..Shared::default()
        }
    }

    pub fn signed_by(self, signers: Vec<Arc<dyn Signer>>) -> Self {
        Shared {
            signers: Arc::new(signers),
            ..self
        }
    }

    pub fn granted_by(self, grants: Grants, lent: Vec<String>) -> Self {
        Shared {
            grants: Arc::new(grants),
            lent: Arc::new(Mutex::new(lent)),
            ..self
        }
    }

    pub fn grants(&self) -> &Grants {
        &self.grants
    }

    pub fn brought(&self, name: &str) {
        let mut lent = self.lent.lock().unwrap_or_else(PoisonError::into_inner);
        lent.retain(|each| each != name);
    }

    pub fn only_reads(&self, service: &Service) -> bool {
        let lent = self.lent.lock().unwrap_or_else(PoisonError::into_inner);
        !lent.contains(&service.name) && self.grants.only_reads(service)
    }

    pub fn held(&self) -> MutexGuard<'_, Vec<Service>> {
        self.services.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn signers(&self) -> &[Arc<dyn Signer>] {
        &self.signers
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Signed {
    pub scheme: String,
    user: String,
    secret: String,
}

impl std::fmt::Debug for Signed {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Signed({})", self.scheme)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    pub name: String,
    pub kind: Kind,
    pub url: String,
    pub routes: Vec<(String, String)>,
    pub about: String,
    pub headers: Result<Vec<(String, String)>, String>,
    pub signing: Option<Signed>,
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
