use json::Value;
use sdk::fields::object;
use std::sync::Arc;
use wire::peer::{Answer, Fault, GiveUp, Peer, Serve};

pub(crate) const GONE: &str = "the channel is gone; start the engine again";

#[derive(Clone)]
pub(crate) struct Link {
    pub(crate) peer: Arc<Peer>,
    pub(crate) within: u64,
}

impl Link {
    pub(crate) fn call(&self, method: &str, params: Value, serve: Serve) -> Answer {
        self.peer.call(method, params, Some(self.within), serve)
    }

    pub(crate) fn call_until(
        &self,
        method: &str,
        params: Value,
        serve: Serve,
        give_up: GiveUp,
    ) -> Answer {
        let within = Some(self.within);
        self.peer.call_until(method, params, within, serve, give_up)
    }

    pub(crate) fn ask(&self, method: &str, params: Vec<(&str, Value)>) -> Result<Value, String> {
        let refuse = |asked: &str, _: &Value| refused(asked, method);
        let answered = self.call(method, object(params), &refuse);
        answered.map_err(|fault| failed(method, &fault))
    }

    pub(crate) fn tell(&self, method: &str, params: Vec<(&str, Value)>) {
        let _ = self.peer.notify(method, object(params));
    }
}

pub(crate) fn refused(asked: &str, answering: &str) -> Answer {
    Err(Fault::from(format!(
        "{asked} cannot be asked while answering {answering}; the engine serves only telemetry.span within hook.run and step.run"
    )))
}

pub(crate) fn failed(method: &str, fault: &Fault) -> String {
    format!("the channel failed {method}: {}", fault.message)
}

pub(crate) fn shape(method: &str, error: &str) -> String {
    format!("the channel answered {method} in a shape the engine does not read: {error}")
}
