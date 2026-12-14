use sdk::Platform;
use sdk::ports::{Clock, Http, Random};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Named {
    pub name: String,
    pub version: String,
    pub build: String,
}

pub struct Machine {
    pub http: Arc<dyn Http>,
    pub clock: Arc<dyn Clock>,
    pub random: Arc<dyn Random>,
    pub platform: Platform,
    pub engine: Named,
    pub home: String,
}
