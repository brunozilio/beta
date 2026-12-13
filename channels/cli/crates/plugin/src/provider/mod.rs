mod declared;
mod extras;
mod guest;
mod guest_calls;
mod guest_ports;
mod host;
mod host_ports;
mod ports_wire;
mod states;
#[cfg(test)]
mod tests;

pub use declared::Declared;
pub use guest::Served;
pub use host::Remote;

use crate::codec::Wire;
use crate::peer::Fault;
use json::Value;
use sdk::{Kind, Refusal};

pub const RELEASE: &str = "provider.release";

pub fn refusal_of(fault: Fault) -> Refusal {
    Refusal::take(&fault.data).unwrap_or_else(|_| Refusal::new(Kind::Provider, fault.message))
}

pub fn fault_of(refusal: &Refusal) -> Fault {
    Fault {
        message: refusal.message.clone(),
        data: refusal.put(),
    }
}

fn param<T: Wire>(params: &Value, name: &str) -> Result<T, Fault> {
    T::take(params.get(name).unwrap_or(&Value::Null))
        .map_err(|error| Fault::from(format!("{name}: {error}")))
}
