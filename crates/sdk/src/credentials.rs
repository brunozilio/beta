use crate::model::Config;
use crate::provider::Provider;
use crate::settings::Settings;
use std::sync::Arc;

pub trait Credentials: Send + Sync {
    fn get(&self) -> Result<Option<Config>, String>;

    fn put(&self, config: &Config) -> Result<(), String>;
}

#[derive(Clone)]
pub struct Instance<'a> {
    pub provider: Arc<dyn Provider>,
    pub credentials: Arc<dyn Credentials + 'a>,
    pub settings: Settings,
}

impl Instance<'_> {
    pub fn id(&self) -> &'static str {
        self.provider.info().id
    }
}
