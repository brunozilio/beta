use crate::codec::{Fields, get};
use crate::peer::{Answer, Fault, Peer};
use json::Value;
use std::sync::Arc;

pub const OPEN: &str = "gateway.open";
pub const CLOSE: &str = "gateway.close";

pub trait Gateway: Send + Sync {
    fn name(&self) -> &str;

    fn open(&self, given: &Value) -> Result<Value, String>;

    fn close(&self) -> Result<(), String>;
}

pub struct Remote {
    peer: Arc<Peer>,
    name: String,
}

impl Remote {
    pub fn new(peer: Arc<Peer>, name: String) -> Remote {
        Remote { peer, name }
    }

    fn asked(&self, method: &str, given: Option<&Value>) -> Result<Value, String> {
        let refuse = |method: &str, _: &Value| {
            Err(Fault::from(format!(
                "the program lends no {method} to a gateway"
            )))
        };
        let mut fields = Fields::new().with("name", &self.name);
        if let Some(given) = given {
            fields = fields.value("given", given.clone());
        }
        Ok(self.peer.call(method, fields.done(), None, &refuse)?)
    }
}

impl Gateway for Remote {
    fn name(&self) -> &str {
        &self.name
    }

    fn open(&self, given: &Value) -> Result<Value, String> {
        self.asked(OPEN, Some(given))
    }

    fn close(&self) -> Result<(), String> {
        self.asked(CLOSE, None).map(|_| ())
    }
}

pub fn served(gateways: &[Arc<dyn Gateway>], method: &str, params: &Value) -> Answer {
    let name: String = get(params, "name")?;
    let gateway = gateways
        .iter()
        .find(|each| each.name() == name)
        .ok_or_else(|| Fault::from(format!("this plugin has no {name} gateway")))?;
    match method {
        OPEN => {
            let given = params.get("given").cloned().unwrap_or(Value::Null);
            Ok(gateway.open(&given)?)
        }
        _ => {
            gateway.close()?;
            Ok(Value::Null)
        }
    }
}
