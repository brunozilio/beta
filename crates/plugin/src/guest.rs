use crate::codec::{Fields, Wire};
use crate::gateway::{self, Gateway};
use crate::host::{DESCRIBE, PROTOCOL};
use crate::peer::{Answer, Asked, Handler, Peer};
use crate::provider::{Declared, Served};
use crate::signer::{SIGN, signed};
use json::Value;
use sdk::{Provider, Signer};
use std::sync::Arc;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct Offer {
    pub providers: Vec<Arc<dyn Provider>>,
    pub signers: Vec<Arc<dyn Signer>>,
    pub gateways: Vec<Arc<dyn Gateway>>,
    pub connectors: Vec<Value>,
    pub watches: Vec<Value>,
    pub words: Vec<(String, String)>,
}

pub struct Guest {
    offer: Offer,
    served: Served,
}

impl Guest {
    pub fn new(offer: Offer) -> Guest {
        Guest {
            served: Served::new(offer.providers.clone()),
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
            .with("signers", &schemes)
            .with("gateways", &gateways)
            .with("connectors", &offer.connectors)
            .with("watches", &offer.watches)
            .value("words", Value::Object(words))
            .done()
    }
}

impl Handler for Guest {
    fn handle(&self, peer: &Peer, asked: Asked<'_>) -> Answer {
        match asked.method {
            DESCRIBE => Ok(self.description()),
            SIGN => signed(&self.offer.signers, asked.params),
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

pub fn serve(offer: Offer) -> String {
    let guest = Arc::new(Guest::new(offer));
    let input = Box::new(std::io::stdin());
    let output = Box::new(std::io::stdout());
    let peer = Peer::start("program", input, output, guest);
    peer.wait()
}
