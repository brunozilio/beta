mod call;
mod config;
mod get;
pub mod grant;
mod lookup;
mod mcp;
mod post;
#[cfg(test)]
mod testing;
mod veracode;
mod wire;

use grant::Grant;
use json::Value;
use sdk::Tool;
use std::cell::RefCell;
use std::rc::Rc;

pub use config::{load, service};
pub use veracode::Keys;
pub use wire::{Wire, offered, reach};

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

pub type Shared = Rc<RefCell<Vec<Service>>>;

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
    pub store: String,
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn tools(services: &Shared) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(get::ConnectorGet {
            services: Rc::clone(services),
        }),
        Box::new(post::ConnectorPost {
            services: Rc::clone(services),
        }),
        Box::new(call::ConnectorCall {
            services: Rc::clone(services),
        }),
    ]
}
