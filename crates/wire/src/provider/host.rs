use super::{Declared, Handle, none, refusal_of};
use crate::codec::{Fields, Wire, pairs, pairs_of};
use crate::peer::{Answer, Peer};
use json::Value;
use sdk::{
    Account, Call, Config, Ctx, EncodeInput, Event, Frame, Info, Kind, Model, Page, PlanLimits,
    Pricing, Provider, Refusal, Refused, Request, Routing, Session, Setting, State, WebSearch,
};
use std::sync::{Arc, Mutex, PoisonError};

pub type Lend = fn(&Ctx, &str, &Value) -> Answer;

pub struct Remote {
    peer: Arc<Peer>,
    declared: Declared,
    settings: &'static [Setting],
    lend: Lend,
    failed: Mutex<Vec<(&'static str, String)>>,
}

fn kept(settings: &[Setting]) -> &'static [Setting] {
    static KNOWN: Mutex<Vec<&'static [Setting]>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = known.iter().find(|each| **each == settings) {
        return found;
    }
    let kept: &'static [Setting] = settings.to_vec().leak();
    known.push(kept);
    kept
}

pub fn context(ctx: &Ctx) -> Value {
    Fields::new()
        .with("settings", ctx.settings)
        .with("platform", ctx.platform)
        .done()
}

impl Remote {
    pub fn new(peer: Arc<Peer>, declared: Declared, lend: Lend) -> Remote {
        let settings = kept(&declared.settings);
        Remote {
            peer,
            declared,
            settings,
            lend,
            failed: Mutex::new(Vec::new()),
        }
    }

    pub fn declared(&self) -> &Declared {
        &self.declared
    }

    fn fields(&self) -> Fields {
        Fields::new().value("provider", Value::String(self.declared.info.id.to_string()))
    }

    pub fn ask(&self, ctx: Option<&Ctx>, method: &str, params: Fields) -> Answer {
        let params = match ctx {
            Some(ctx) => params.value("ctx", context(ctx)),
            None => params,
        };
        let lent = |asked: &str, given: &Value| match ctx {
            Some(ctx) => (self.lend)(ctx, asked, given),
            None => none(asked, given),
        };
        self.peer.call(method, params.done(), None, &lent)
    }

    pub fn ask_for<T: Wire>(
        &self,
        ctx: Option<&Ctx>,
        method: &str,
        params: Fields,
    ) -> Result<T, String> {
        let answer = self.ask(ctx, method, self.fields().value("call", params.done()))?;
        T::take(&answer).map_err(|error| {
            format!(
                "{} answered {method} in a shape this program does not read ({error}); update it",
                self.peer.called()
            )
        })
    }

    fn config(config: &Config) -> Fields {
        Fields::new().with("config", config)
    }

    fn noted<T: Default>(&self, method: &'static str, answer: Result<T, String>) -> T {
        let mut failed = self.failed.lock().unwrap_or_else(PoisonError::into_inner);
        failed.retain(|(each, _)| *each != method);
        answer.unwrap_or_else(|error| {
            failed.push((method, error));
            T::default()
        })
    }

    fn unbuilt(&self) -> Result<(), Refusal> {
        let mut failed = self.failed.lock().unwrap_or_else(PoisonError::into_inner);
        let said: Vec<String> = failed
            .drain(..)
            .map(|(method, error)| format!("{method} failed: {error}"))
            .collect();
        match said.is_empty() {
            true => Ok(()),
            false => Err(Refusal::new(Kind::Provider, said.join("; "))),
        }
    }
}

fn refused(refusal: &Refused) -> Fields {
    Fields::new()
        .with("status", &u64::from(refusal.status))
        .value("headers", pairs(refusal.headers))
        .with("body", &refusal.body.to_string())
}

fn request(peer: &Arc<Peer>, answer: &Value) -> Result<Request, String> {
    let state: u64 = crate::codec::get(answer, "state")?;
    Ok(Request {
        url: crate::codec::get(answer, "url")?,
        headers: pairs_of(answer.get("headers").unwrap_or(&Value::Null))?,
        body: crate::codec::get(answer, "body")?,
        state: State::new(Handle::new(state, Arc::downgrade(peer))),
        framing: crate::codec::get(answer, "framing")?,
    })
}

impl Provider for Remote {
    fn info(&self) -> Info {
        self.declared.info.clone()
    }

    fn settings(&self) -> &'static [Setting] {
        self.settings
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        self.noted(
            "base",
            self.ask_for(Some(ctx), "base", Self::config(config)),
        )
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        let answer: Result<Value, String> =
            self.ask_for(Some(ctx), "headers", Self::config(config));
        self.noted("headers", answer.and_then(|value| pairs_of(&value)))
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        self.unbuilt()?;
        let call = Fields::new()
            .with("turn", input.turn)
            .with("model", &input.model.cloned())
            .with("config", input.config)
            .with("base", &input.base.to_string());
        let params = self.fields().value("call", call.done());
        let answer = self.ask(Some(ctx), "encode", params).map_err(refusal_of)?;
        request(&self.peer, &answer).map_err(|error| Refusal::new(Kind::Provider, error))
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        let handle = state.get_mut::<Handle>()?;
        let call = Fields::new()
            .with("state", &handle.id)
            .with("frames", &frames.to_vec())
            .with("end", &end);
        self.ask_for(None, "frame", call)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        let params = self.fields().value("call", self::refused(refused).done());
        let answer = self.ask(None, "classify", params);
        answer
            .map_err(refusal_of)
            .and_then(|value| {
                Refusal::take(&value).map_err(|error| Refusal::new(Kind::Provider, error))
            })
            .unwrap_or_else(|refusal| refusal)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Option<Call> {
        let call = Self::config(config).with("after", &after.to_string());
        self.ask_for(Some(ctx), "catalog", call).ok().flatten()
    }

    fn page(&self, ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        let call = Self::config(config).with("value", value);
        self.ask_for(Some(ctx), "page", call)
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        let answer: Value = self.ask_for(None, "check", Self::config(config))?;
        match answer {
            Value::Null => Ok(()),
            _ => Err("the provider answered check with something other than nothing".to_string()),
        }
    }

    fn finish(&self, ctx: &Ctx, config: &Config, models: Vec<Model>) -> Vec<Model> {
        let call = Self::config(config).with("models", &models);
        self.ask_for(Some(ctx), "finish", call).unwrap_or(models)
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        self.ask_for(Some(ctx), "sign_in", Fields::new())
    }

    fn routing(&self) -> Routing {
        self.declared.routing.clone()
    }

    fn pricing(&self) -> Pricing {
        self.declared.pricing.clone()
    }

    fn session(&self) -> Option<&dyn Session> {
        self.declared.session.then_some(self as &dyn Session)
    }

    fn plan_limits(&self) -> Option<&dyn PlanLimits> {
        self.declared.plan_limits.then_some(self as &dyn PlanLimits)
    }

    fn web_search(&self) -> Option<&dyn WebSearch> {
        self.declared.web_search.then_some(self as &dyn WebSearch)
    }

    fn account(&self) -> Option<&dyn Account> {
        self.declared.account.then_some(self as &dyn Account)
    }
}

#[cfg(test)]
mod tests;
