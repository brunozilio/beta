use super::catalog::{Unlisted, refused, renewed};
use super::{Host, Session, split};
use crate::engine::ctx;
use sdk::{Config, Plan, Provider, Settings};
use std::sync::Arc;

pub(super) struct Limits {
    id: String,
    provider: Arc<dyn Provider>,
    config: Config,
    settings: Settings,
}

impl Session<'_> {
    pub fn plan_limits(&self, language: &str) -> Result<Plan, String> {
        self.limits()
            .and_then(|limits| limits.read(self.host, language))
    }

    pub fn plan_limits_of(&self, id: &str, language: &str) -> Result<Plan, String> {
        let mut limits = self.limits_of(id)?;
        let unread = match limits.asked(self.host, language) {
            Ok(plan) => return Ok(plan),
            Err(unread) => unread,
        };
        let ctx = ctx(self.host, &limits.settings);
        let provider = limits.provider.as_ref();
        if !unread.renewable || !renewed(provider, &ctx, &mut limits.config)? {
            return Err(unread.message);
        }
        let instance = self.parts.found(id)?;
        instance.credentials.put(&limits.config)?;
        limits.read(self.host, language)
    }

    pub(super) fn limits(&self) -> Result<Limits, String> {
        let (id, _) = split(&self.saved.model)?;
        self.limits_of(id)
    }

    fn limits_of(&self, id: &str) -> Result<Limits, String> {
        let instance = self.parts.found(id)?;
        if instance.provider.plan_limits().is_none() {
            return Err(silent(id));
        }
        let config = instance.credentials.get()?;
        let config = config.ok_or_else(|| format!("{id} is not connected; connect it first"))?;
        Ok(Limits {
            id: id.to_string(),
            provider: Arc::clone(&instance.provider),
            config,
            settings: instance.settings.clone(),
        })
    }
}

fn silent(id: &str) -> String {
    format!("{id} does not report plan limits")
}

impl Limits {
    pub(super) fn read(&self, host: &Host, language: &str) -> Result<Plan, String> {
        self.asked(host, language).map_err(|unread| unread.message)
    }

    fn asked(&self, host: &Host, language: &str) -> Result<Plan, Unlisted> {
        let id = &self.id;
        let Some(limits) = self.provider.plan_limits() else {
            return Err(silent(id).into());
        };
        let ctx = ctx(host, &self.settings);
        let call = limits
            .limits(&ctx, &self.config)
            .ok_or_else(|| format!("{id} reports plan limits only for a subscription sign-in"))?;
        let reply = match &call.body {
            Some(body) => host.http.post(&call.url, &call.headers, body)?,
            None => host.http.get(&call.url, &call.headers)?,
        };
        if reply.status >= 400 {
            let message = format!(
                "{id} refused the plan limits (HTTP {}); try again, or sign in again with /provider {id}",
                reply.status
            );
            return Err(Unlisted {
                message,
                ..refused(self.provider.as_ref(), reply.status, &reply.body)
            });
        }
        let value = json::parse(&reply.body).map_err(|_| {
            format!("{id} answered the plan limits with something that is not JSON")
        })?;
        Ok(limits.windows(&ctx, &value, language)?)
    }
}
