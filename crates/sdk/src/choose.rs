use crate::model::Model;
use crate::provider::Provider;
use json::Value;

pub struct Choosing<'a> {
    pub config: &'a Value,
    pub provider: &'a dyn Provider,
    pub models: &'a [Model],
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pick {
    pub model: Option<String>,
    pub effort: Option<String>,
}

pub trait Models: Send + Sync {
    fn pick(&self, name: &str, choosing: &Choosing) -> Option<Pick>;

    fn offered(&self) -> Option<Offered> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offered {
    pub names: &'static [&'static str],
    pub about: &'static str,
}
