use json::Value;
use runtime::held;
use std::sync::{Arc, Mutex, Weak};
use wire::peer::{Answer, Fault, Peer, Serve};

pub(crate) const GONE: &str = "the channel closed the connection; open the session again";

pub(crate) struct Link {
    peer: Weak<Peer>,
    pub(crate) session: Mutex<String>,
    pub(crate) metadata: Mutex<Value>,
}

impl Link {
    pub(crate) fn new(peer: Weak<Peer>) -> Arc<Link> {
        Arc::new(Link {
            peer,
            session: Mutex::new(String::new()),
            metadata: Mutex::new(Value::Object(Vec::new())),
        })
    }

    pub(crate) fn session(&self) -> String {
        held(&self.session).clone()
    }

    pub(crate) fn metadata(&self) -> Value {
        held(&self.metadata).clone()
    }

    pub(crate) fn keep(&self, metadata: Value) {
        *held(&self.metadata) = metadata;
    }

    pub(crate) fn call(
        &self,
        method: &str,
        mut params: Vec<(String, Value)>,
        serve: Serve,
    ) -> Answer {
        let peer = self.peer.upgrade().ok_or_else(|| Fault::from(GONE))?;
        params.insert(0, ("session".to_string(), Value::String(self.session())));
        peer.call(method, Value::Object(params), None, serve)
    }

    pub(crate) fn notify(&self, method: &str, mut params: Vec<(String, Value)>) {
        let Some(peer) = self.peer.upgrade() else {
            return;
        };
        params.insert(0, ("session".to_string(), Value::String(self.session())));
        let _ = peer.notify(method, Value::Object(params));
    }
}

pub(crate) fn field(name: &str, value: Value) -> (String, Value) {
    (name.to_string(), value)
}

pub(crate) fn span(trace: &str, id: &str) -> Value {
    Value::Object(vec![field("trace", text(trace)), field("id", text(id))])
}

pub(crate) fn text(value: &str) -> Value {
    Value::String(value.to_string())
}
