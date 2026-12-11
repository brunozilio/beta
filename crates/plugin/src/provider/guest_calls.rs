use super::states::States;
use super::{fault_of, param};
use crate::codec::{Fields, Wire, pairs, pairs_of};
use crate::peer::{Answer, Fault};
use json::Value;
use sdk::{
    Account, Config, Ctx, EncodeInput, Frame, Model, PlanLimits, Provider, Refused, Session,
    TokenAnswer, Tokens, Turn, WebSearch,
};

pub struct Called<'a> {
    pub provider: &'a dyn Provider,
    pub states: &'a States,
    pub ctx: &'a Ctx<'a>,
    pub call: &'a Value,
}

impl Called<'_> {
    fn get<T: Wire>(&self, name: &str) -> Result<T, Fault> {
        param(self.call, name)
    }

    fn config(&self) -> Result<Config, Fault> {
        self.get("config")
    }

    fn lacking(&self, what: &str) -> Fault {
        Fault::from(format!(
            "the provider {} has no {what}",
            self.provider.info().id
        ))
    }

    fn session(&self) -> Result<&dyn Session, Fault> {
        self.provider
            .session()
            .ok_or_else(|| self.lacking("session"))
    }

    fn plan_limits(&self) -> Result<&dyn PlanLimits, Fault> {
        self.provider
            .plan_limits()
            .ok_or_else(|| self.lacking("plan limits"))
    }

    fn web_search(&self) -> Result<&dyn WebSearch, Fault> {
        self.provider
            .web_search()
            .ok_or_else(|| self.lacking("web search"))
    }

    fn account(&self) -> Result<&dyn Account, Fault> {
        self.provider
            .account()
            .ok_or_else(|| self.lacking("account"))
    }
}

fn put<T: Wire>(value: T) -> Answer {
    Ok(value.put())
}

fn failed<T: Wire>(outcome: Result<T, String>) -> Answer {
    outcome.map(|value| value.put()).map_err(Fault::from)
}

fn encode(called: &Called) -> Answer {
    let turn: Turn = called.get("turn")?;
    let model: Option<Model> = called.get("model")?;
    let config = called.config()?;
    let base: String = called.get("base")?;
    let input = EncodeInput {
        turn: &turn,
        model: model.as_ref(),
        config: &config,
        base: &base,
    };
    let request = called
        .provider
        .encode(called.ctx, &input)
        .map_err(|refusal| fault_of(&refusal))?;
    let state = called.states.keep(request.state);
    Ok(Fields::new()
        .with("url", &request.url)
        .value("headers", pairs(&request.headers))
        .with("body", &request.body)
        .with("framing", &request.framing)
        .with("state", &state)
        .done())
}

fn frame(called: &Called) -> Answer {
    let id: u64 = called.get("state")?;
    let frames: Vec<Frame> = called.get("frames")?;
    let end: bool = called.get("end")?;
    let mut state = called.states.take(id)?;
    let events = called.provider.frame(&mut state, &frames, end);
    called.states.put_back(id, state);
    failed(events)
}

fn classify(called: &Called) -> Answer {
    let status: u64 = called.get("status")?;
    let headers = pairs_of(called.call.get("headers").unwrap_or(&Value::Null))?;
    let body: String = called.get("body")?;
    let refused = Refused {
        status: u16::try_from(status).map_err(|_| Fault::from("status: not an HTTP status"))?,
        headers: &headers,
        body: &body,
    };
    put(called.provider.classify(&refused))
}

fn tokens(called: &Called) -> Answer {
    let status: u64 = called.get("status")?;
    let body: String = called.get("body")?;
    let previous: Option<Tokens> = called.get("previous")?;
    let now: f64 = called.get("now_ms")?;
    let answer = TokenAnswer {
        status: u16::try_from(status).map_err(|_| Fault::from("status: not an HTTP status"))?,
        body: &body,
        previous: previous.as_ref(),
        now_ms: now as i64,
    };
    failed(called.session()?.tokens(called.ctx, &answer))
}

fn status(called: &Called) -> Result<u16, Fault> {
    let status: u64 = called.get("status")?;
    u16::try_from(status).map_err(|_| Fault::from("status: not an HTTP status"))
}

fn core(called: &Called, method: &str) -> Option<Answer> {
    let (provider, ctx) = (called.provider, called.ctx);
    let config = || called.config();
    Some(match method {
        "base" => config().and_then(|config| put(provider.base(ctx, &config))),
        "headers" => config().map(|config| pairs(&provider.headers(ctx, &config))),
        "encode" => encode(called),
        "frame" => frame(called),
        "classify" => classify(called),
        "catalog" => config().and_then(|config| {
            let after: String = called.get("after")?;
            put(provider.catalog(ctx, &config, &after))
        }),
        "page" => config().and_then(|config| {
            let value: Value = called.get("value")?;
            failed(provider.page(ctx, &config, &value))
        }),
        "check" => config().and_then(|config| {
            provider.check(&config).map_err(Fault::from)?;
            Ok(Value::Null)
        }),
        "finish" => config().and_then(|config| {
            let models: Vec<Model> = called.get("models")?;
            put(provider.finish(ctx, &config, models))
        }),
        "sign_in" => failed(provider.sign_in(ctx)),
        _ => return None,
    })
}

fn extra(called: &Called, method: &str) -> Answer {
    let ctx = called.ctx;
    match method {
        "session.refresh" => {
            let previous: Tokens = called.get("previous")?;
            put(called.session()?.refresh(ctx, &previous))
        }
        "session.tokens" => tokens(called),
        "session.retries_after_refresh" => {
            put(called.session()?.retries_after_refresh(status(called)?))
        }
        "plan_limits.limits" => put(called.plan_limits()?.limits(ctx, &called.config()?)),
        "plan_limits.windows" => {
            let value: Value = called.get("value")?;
            let language: String = called.get("language")?;
            failed(called.plan_limits()?.windows(ctx, &value, &language))
        }
        "web_search.search" => {
            let query: String = called.get("query")?;
            put(called.web_search()?.search(ctx, &called.config()?, &query))
        }
        "web_search.hits" => {
            let value: Value = called.get("value")?;
            failed(called.web_search()?.hits(&value))
        }
        "account.key" => put(called.account()?.account_key(&called.config()?)),
        "account.name" => {
            let shown: String = called.get("shown")?;
            put(called.account()?.account_name(&shown))
        }
        other => Err(Fault::from(format!(
            "this plugin does not know {other}; update the plugin or the program"
        ))),
    }
}

pub fn run(called: &Called, method: &str) -> Answer {
    core(called, method).unwrap_or_else(|| extra(called, method))
}
