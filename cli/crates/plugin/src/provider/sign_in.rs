use super::Remote;
use crate::codec::Fields;
use sdk::{Config, Ctx, Provider};
use std::sync::Arc;

pub const SIGN_IN: &str = "sign_in";

pub type SignIn = fn(&Ctx) -> Result<Config, String>;

enum Way {
    There(Arc<Remote>),
    Here(&'static str, SignIn),
}

pub struct Signs(Way);

impl Signs {
    pub fn new(remote: Arc<Remote>) -> Signs {
        Signs(Way::There(remote))
    }

    pub fn here(id: &'static str, sign_in: SignIn) -> Signs {
        Signs(Way::Here(id, sign_in))
    }

    pub fn id(&self) -> &'static str {
        match &self.0 {
            Way::There(remote) => remote.info().id,
            Way::Here(id, _) => id,
        }
    }

    pub fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        match &self.0 {
            Way::There(remote) => remote.ask_for(Some(ctx), SIGN_IN, Fields::new()),
            Way::Here(_, sign_in) => sign_in(ctx),
        }
    }
}

pub fn none(provider: &str) -> String {
    format!("{provider} connects with an API key; there is no sign-in")
}
