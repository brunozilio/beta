use super::Remote;
use crate::codec::Fields;
use json::Value;
use sdk::{
    Account, Call, Config, Ctx, Form, Hit, Plan, PlanLimits, Session, TokenAnswer, Tokens,
    WebSearch,
};

impl Session for Remote {
    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        let call = Fields::new().with("previous", previous);
        self.ask_for(Some(ctx), "session.refresh", call)
            .ok()
            .flatten()
    }

    fn tokens(&self, ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        let call = Fields::new()
            .with("status", &u64::from(answer.status))
            .with("body", &answer.body.to_string())
            .with("previous", &answer.previous.cloned())
            .value("now_ms", Value::Number(answer.now_ms as f64));
        self.ask_for(Some(ctx), "session.tokens", call)
    }

    fn retries_after_refresh(&self, status: u16) -> bool {
        let call = Fields::new().with("status", &u64::from(status));
        self.ask_for(None, "session.retries_after_refresh", call)
            .unwrap_or(false)
    }
}

impl PlanLimits for Remote {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        let call = Fields::new().with("config", config);
        self.ask_for(Some(ctx), "plan_limits.limits", call)
            .ok()
            .flatten()
    }

    fn windows(&self, ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        let call = Fields::new()
            .with("value", value)
            .with("language", &language.to_string());
        self.ask_for(Some(ctx), "plan_limits.windows", call)
    }
}

impl WebSearch for Remote {
    fn search(&self, ctx: &Ctx, config: &Config, query: &str) -> Option<Call> {
        let call = Fields::new()
            .with("config", config)
            .with("query", &query.to_string());
        self.ask_for(Some(ctx), "web_search.search", call)
            .ok()
            .flatten()
    }

    fn hits(&self, value: &Value) -> Result<Vec<Hit>, String> {
        self.ask_for(None, "web_search.hits", Fields::new().with("value", value))
    }
}

impl Account for Remote {
    fn account_key(&self, config: &Config) -> Option<String> {
        let call = Fields::new().with("config", config);
        self.ask_for(None, "account.key", call).ok().flatten()
    }

    fn account_name(&self, shown: &str) -> String {
        let call = Fields::new().with("shown", &shown.to_string());
        self.ask_for(None, "account.name", call)
            .unwrap_or_else(|_| shown.to_string())
    }
}
