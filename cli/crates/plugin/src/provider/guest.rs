use super::guest_calls::{Called, run};
use super::guest_ports::Lent;
use super::states::States;
use super::{Declared, RELEASE, SignIn, param};
use crate::codec::Wire;
use crate::peer::{Answer, Asked, Fault, Handler, Peer};
use json::Value;
use sdk::{Ctx, Platform, Provider, Settings};
use std::sync::Arc;

pub struct Served {
    providers: Vec<Arc<dyn Provider>>,
    sign_ins: Vec<(&'static str, SignIn)>,
    states: States,
}

impl Served {
    pub fn new(providers: Vec<Arc<dyn Provider>>, sign_ins: Vec<(&'static str, SignIn)>) -> Served {
        Served {
            providers,
            sign_ins,
            states: States::default(),
        }
    }

    fn provider(&self, params: &Value) -> Result<&dyn Provider, Fault> {
        let id: String = param(params, "provider")?;
        self.providers
            .iter()
            .find(|each| each.info().id == id)
            .map(|each| &**each)
            .ok_or_else(|| Fault::from(format!("this plugin serves no provider named {id}")))
    }

    pub fn declare(&self) -> Value {
        let declared: Vec<Declared> = self
            .providers
            .iter()
            .map(|each| Declared::of(&**each))
            .collect();
        declared.put()
    }

    #[cfg(test)]
    pub fn streams(&self) -> usize {
        self.states.count()
    }
}

fn context(params: &Value) -> Result<(Settings, Platform), Fault> {
    let none = Platform {
        os: String::new(),
        arch: String::new(),
    };
    match params.get("ctx") {
        Some(ctx) => Ok((param(ctx, "settings")?, param(ctx, "platform")?)),
        None => Ok((Settings::default(), none)),
    }
}

impl Handler for Served {
    fn handle(&self, peer: &Arc<Peer>, asked: Asked<'_>) -> Answer {
        let provider = self.provider(asked.params)?;
        let (settings, platform) = context(asked.params)?;
        let lent = Lent::new(peer, asked.id);
        let ctx = Ctx {
            settings: &settings,
            platform: &platform,
            http: &lent,
            clock: &lent,
            random: &lent,
            browser: &lent,
            callback: &lent,
        };
        let call = asked.params.get("call").unwrap_or(&Value::Null);
        let id = provider.info().id;
        let sign_in = self.sign_ins.iter().find(|(each, _)| *each == id);
        let called = Called {
            provider,
            sign_in: sign_in.map(|(_, sign_in)| *sign_in),
            states: &self.states,
            ctx: &ctx,
            call,
        };
        run(&called, asked.method)
    }

    fn notified(&self, method: &str, params: &Value) {
        if method == RELEASE
            && let Ok(id) = param::<u64>(params, "state")
        {
            self.states.release(id);
        }
    }
}
