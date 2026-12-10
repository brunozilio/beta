use super::{Session, split};
use crate::engine::ctx;
use sdk::Plan;

const LANGUAGE: &str = "en";

impl Session<'_> {
    pub fn plan_limits(&self) -> Result<Plan, String> {
        let (id, _) = split(&self.saved.model)?;
        let provider = self.parts.provider(id)?;
        let limits = provider
            .plan_limits()
            .ok_or_else(|| format!("{id} does not report plan limits"))?;
        let config = self
            .saved
            .config(id)
            .ok_or_else(|| format!("{id} is not connected; connect it first"))?;
        let settings = self.saved.settings(id, provider.settings());
        let ctx = ctx(self.host, &settings);
        let call = limits
            .limits(&ctx, config)
            .ok_or_else(|| format!("{id} reports plan limits only for a subscription sign-in"))?;
        let reply = match &call.body {
            Some(body) => self.host.http.post(&call.url, &call.headers, body)?,
            None => self.host.http.get(&call.url, &call.headers)?,
        };
        if reply.status >= 400 {
            return Err(format!(
                "{id} refused the plan limits (HTTP {}); try again, or sign in again with /connect {id}",
                reply.status
            ));
        }
        let value = json::parse(&reply.body).map_err(|_| {
            format!("{id} answered the plan limits with something that is not JSON")
        })?;
        limits.windows(&ctx, &value, LANGUAGE)
    }
}
