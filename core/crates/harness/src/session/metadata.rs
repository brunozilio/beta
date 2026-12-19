use super::Session;
use json::Value;
use runtime::held;

impl Session<'_> {
    pub fn metadata(&self) -> Value {
        held(&self.hooked.metadata).clone()
    }
}
