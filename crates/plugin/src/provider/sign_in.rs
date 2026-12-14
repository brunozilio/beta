use super::Remote;
use crate::codec::Fields;
use sdk::{Config, Ctx, Provider};
use std::sync::Arc;

pub const SIGN_IN: &str = "sign_in";

pub type SignIn = fn(&Ctx) -> Result<Config, String>;

pub struct Signs {
    remote: Arc<Remote>,
}

impl Signs {
    pub fn new(remote: Arc<Remote>) -> Signs {
        Signs { remote }
    }

    pub fn id(&self) -> &'static str {
        self.remote.info().id
    }

    pub fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        self.remote.ask_for(Some(ctx), SIGN_IN, Fields::new())
    }
}

pub fn none(provider: &str) -> String {
    format!("{provider} connects with an API key; there is no sign-in")
}
