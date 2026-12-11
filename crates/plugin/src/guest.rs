use crate::host::{DESCRIBE, description};
use crate::peer::{Answer, Asked, Handler, Peer};
use crate::provider::Served;
use json::Value;
use sdk::Provider;
use std::sync::Arc;

pub struct Guest {
    providers: Vec<Arc<dyn Provider>>,
    served: Served,
}

impl Guest {
    pub fn new(providers: Vec<Arc<dyn Provider>>) -> Guest {
        Guest {
            served: Served::new(providers.clone()),
            providers,
        }
    }

    #[cfg(test)]
    pub fn streams(&self) -> usize {
        self.served.streams()
    }
}

impl Handler for Guest {
    fn handle(&self, peer: &Peer, asked: Asked<'_>) -> Answer {
        if asked.method == DESCRIBE {
            return Ok(description(&self.providers));
        }
        self.served.handle(peer, asked)
    }

    fn notified(&self, method: &str, params: &Value) {
        self.served.notified(method, params);
    }
}

pub fn serve(providers: Vec<Arc<dyn Provider>>) -> String {
    let guest = Arc::new(Guest::new(providers));
    let input = Box::new(std::io::stdin());
    let output = Box::new(std::io::stdout());
    let peer = Peer::start("program", input, output, guest);
    peer.wait()
}
