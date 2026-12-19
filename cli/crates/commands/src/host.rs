use sdk::ports::Environment;
use std::ops::Deref;

pub struct Host<'a> {
    pub core: harness::Host<'a>,
    pub env: &'a dyn Environment,
    pub home: String,
}

impl<'a> Deref for Host<'a> {
    type Target = harness::Host<'a>;

    fn deref(&self) -> &Self::Target {
        &self.core
    }
}
