use crate::codec::{Fields, Wire};
use crate::gateway::{self, Gateway};
use crate::host::{DESCRIBE, PROTOCOL};
use crate::model::{self, Model};
use crate::peer::{Answer, Asked, Handler, Peer};
use crate::provider::{Declared, Served, SignIn};
use crate::signer::{SIGN, signed};
use crate::written::{self, Written};
use json::Value;
use sdk::{Hook, Provider, Tool};
use signing::Signer;
use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct Offer {
    pub providers: Vec<Arc<dyn Provider>>,
    pub sign_ins: Vec<(&'static str, SignIn)>,
    pub tiers: Vec<[&'static str; 3]>,
    pub signers: Vec<Arc<dyn Signer>>,
    pub gateways: Vec<Arc<dyn Gateway>>,
    pub connectors: Vec<Value>,
    pub watches: Vec<Value>,
    pub words: Vec<(String, String)>,
    pub skills: Vec<Written>,
    pub agents: Vec<Written>,
    pub workflows: Vec<written::Flow>,
    pub tools: Vec<Arc<dyn Tool>>,
    pub hooks: Vec<Arc<dyn Hook>>,
    pub models: Vec<Model>,
}

fn tiers(tiers: &[[&'static str; 3]]) -> Value {
    let each = |tier: &[&'static str; 3]| {
        Value::Array(
            tier.iter()
                .map(|part| Value::String(part.to_string()))
                .collect(),
        )
    };
    Value::Array(tiers.iter().map(each).collect())
}

fn declared_tools(tools: &[Arc<dyn Tool>]) -> Value {
    let each = |tool: &Arc<dyn Tool>| crate::tool::Declared::of(&**tool).put();
    Value::Array(tools.iter().map(each).collect())
}

fn declared_hooks(hooks: &[Arc<dyn Hook>]) -> Value {
    let each = |hook: &Arc<dyn Hook>| crate::hook::Declared::of(&**hook).put();
    Value::Array(hooks.iter().map(each).collect())
}

pub struct Guest {
    offer: Offer,
    served: Served,
}

impl Guest {
    pub fn new(offer: Offer) -> Guest {
        Guest {
            served: Served::new(offer.providers.clone(), offer.sign_ins.clone()),
            offer,
        }
    }

    #[cfg(test)]
    pub fn streams(&self) -> usize {
        self.served.streams()
    }

    fn description(&self) -> Value {
        let offer = &self.offer;
        let declared: Vec<Declared> = offer
            .providers
            .iter()
            .map(|each| Declared::of(&**each))
            .collect();
        let schemes: Vec<String> = offer
            .signers
            .iter()
            .map(|each| each.scheme().to_string())
            .collect();
        let gateways: Vec<String> = offer
            .gateways
            .iter()
            .map(|each| each.name().to_string())
            .collect();
        let words = offer
            .words
            .iter()
            .map(|(language, text)| (language.clone(), Value::String(text.clone())))
            .collect();
        Fields::new()
            .with("protocol", &PROTOCOL)
            .value("providers", declared.put())
            .value("tiers", tiers(&offer.tiers))
            .with("signers", &schemes)
            .with("gateways", &gateways)
            .with("connectors", &offer.connectors)
            .with("watches", &offer.watches)
            .value("words", Value::Object(words))
            .value("skills", written::put(&offer.skills))
            .value("agents", written::put(&offer.agents))
            .value("workflows", written::put_flows(&offer.workflows))
            .value("tools", declared_tools(&offer.tools))
            .value("hooks", declared_hooks(&offer.hooks))
            .value("models", model::put(&offer.models))
            .done()
    }
}

impl Handler for Guest {
    fn handle(&self, peer: &Arc<Peer>, asked: Asked<'_>) -> Answer {
        match asked.method {
            DESCRIBE => Ok(self.description()),
            SIGN => signed(&self.offer.signers, asked.params),
            crate::tool::RUN => crate::served::tool(&self.offer.tools, peer, &asked),
            crate::hook::RUN => crate::served::hook(&self.offer.hooks, peer, &asked),
            gateway::OPEN | gateway::CLOSE => {
                gateway::served(&self.offer.gateways, asked.method, asked.params)
            }
            _ => self.served.handle(peer, asked),
        }
    }

    fn notified(&self, method: &str, params: &Value) {
        self.served.notified(method, params);
    }
}

fn listed(catalog: &Value, key: &str) -> Result<Vec<Value>, String> {
    let found = catalog.get(key).and_then(Value::as_array);
    let found = found.ok_or_else(|| format!("catalog.json has no `{key}` list"))?;
    Ok(found.to_vec())
}

pub fn catalogued(catalog: &str, words: &[(&str, &str)]) -> Result<Offer, String> {
    let catalog = json::parse(catalog).map_err(|error| format!("catalog.json: {error}"))?;
    let words = words
        .iter()
        .map(|(language, text)| (language.to_string(), text.to_string()));
    Ok(Offer {
        connectors: listed(&catalog, "connectors")?,
        watches: listed(&catalog, "watches")?,
        words: words.collect(),
        ..Offer::default()
    })
}

pub fn run(offer: Result<Offer, String>) -> ExitCode {
    match offer {
        Ok(offer) => {
            serve(offer);
            ExitCode::SUCCESS
        }
        Err(why) => {
            let _ = writeln!(std::io::stderr(), "{why}");
            ExitCode::FAILURE
        }
    }
}

pub fn serve(offer: Offer) -> String {
    let guest = Arc::new(Guest::new(offer));
    let input = Box::new(std::io::stdin());
    let output = Box::new(std::io::stdout());
    let peer = Peer::start(crate::host::guest(), input, output, guest);
    peer.wait()
}
