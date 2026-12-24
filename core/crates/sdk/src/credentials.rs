use crate::model::Config;
use crate::provider::Provider;
use crate::settings::Settings;
use std::sync::Arc;

const GONE: &str = "this account was disconnected meanwhile; connect it again";

pub type Renew<'r> = &'r dyn Fn(&Config) -> Result<Config, String>;

#[derive(Clone, PartialEq)]
pub struct Renewal {
    pub config: Config,
    pub made: bool,
    pub unkept: Option<String>,
}

pub trait Credentials: Send + Sync {
    fn get(&self) -> Result<Option<Config>, String>;

    fn put(&self, config: &Config) -> Result<(), String>;

    fn renewed(&self, refused: &Config, renew: Renew) -> Result<Renewal, String> {
        renewed(self, refused, renew)
    }
}

fn another<C: Credentials + ?Sized>(
    credentials: &C,
    refused: &Config,
) -> Result<(Config, bool), String> {
    let kept = credentials.get()?.ok_or(GONE)?;
    let other = kept.access_token() != refused.access_token() || kept.api_key != refused.api_key;
    Ok((kept, other))
}

pub fn renewed<C: Credentials + ?Sized>(
    credentials: &C,
    refused: &Config,
    renew: Renew,
) -> Result<Renewal, String> {
    let found = |config| Renewal {
        config,
        made: false,
        unkept: None,
    };
    let (kept, other) = another(credentials, refused)?;
    if other {
        return Ok(found(kept));
    }
    match renew(&kept) {
        Ok(config) => Ok(Renewal {
            unkept: credentials.put(&config).err(),
            made: true,
            config,
        }),
        Err(why) => match another(credentials, refused) {
            Ok((kept, true)) => Ok(found(kept)),
            _ => Err(why),
        },
    }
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

#[cfg(test)]
mod tests;
