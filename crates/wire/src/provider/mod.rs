mod declared;
mod extras;
mod handle;
mod host;

pub use declared::Declared;
pub use handle::Handle;
pub use host::{Lend, Remote, context};

use crate::codec::Wire;
use crate::peer::{Answer, Fault};
use json::Value;
use sdk::{Ctx, Kind, Refusal};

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

pub fn param<T: Wire>(params: &Value, name: &str) -> Result<T, Fault> {
    T::take(params.get(name).unwrap_or(&Value::Null))
        .map_err(|error| Fault::from(format!("{name}: {error}")))
}

pub fn unlent(_ctx: &Ctx, method: &str, _params: &Value) -> Answer {
    Err(Fault::from(format!(
        "{method} is not lent over this wire; reach the network with the ports of your own side"
    )))
}

pub fn none(method: &str, _params: &Value) -> Answer {
    Err(Fault::from(format!(
        "{method} is not lent to this call; the provider must ask for it where a context is given"
    )))
}
