use super::Grok;
use crate::jv::Jv;
use crate::support::limits::{instant, number, pick, titled, window};
use crate::support::pair;
use crate::wires::expect_object;
use json::Value;
use sdk::{Call, Config, Ctx, Plan, PlanLimits, Provider};

fn first<'a>(values: &[&'a Value]) -> &'a Value {
    values
        .iter()
        .find(|value| !matches!(value, Value::Null))
        .copied()
        .unwrap_or(&Value::Null)
}

fn used_of(value: &Value) -> Option<f64> {
    let config = match value.at("config") {
        Value::Null => value,
        found => found,
    };
    number(first(&[
        config.at("creditUsagePercent"),
        config.at("credit_usage_percent"),
    ]))
}

fn reset_of(value: &Value) -> Option<String> {
    let config = value.at("config");
    let period = first(&[
        config.at("currentPeriod"),
        value.at("currentPeriod"),
        config.at("current_period"),
    ]);
    instant(first(&[
        period.at("end"),
        period.at("endsAt"),
        period.at("end_at"),
    ]))
}

impl PlanLimits for Grok {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        if config.keyed() {
            return None;
        }
        let mut headers: Vec<(String, String)> = self
            .headers(ctx, config)
            .into_iter()
            .filter(|(name, _)| name != "accept")
            .collect();
        headers.push(pair("accept", "application/json"));
        Some(Call {
            url: ctx.settings.get("usage_url").to_string(),
            headers,
            body: None,
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        expect_object(value, "Grok billing")?;
        let label = pick(language, "Credits", "Créditos", "Créditos");
        let found = used_of(value)
            .map(|used| window("credits", label, used, reset_of(value)))
            .into_iter()
            .collect();
        let tier = first(&[
            value.at("subscription_tier"),
            value.at("subscriptionTier"),
            value.at("config").at("subscription_tier"),
        ]);
        Ok(Plan {
            plan: titled(tier),
            windows: found,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::grok::Grok;
    use crate::grok::testing::signed_in;
    use crate::support::host::{Env, FakeHost, header, keyed};
    use json::Value;
    use sdk::{PlanLimits, Provider};

    #[test]
    fn the_credit_share_used_and_the_plan_are_read_from_the_billing_answer() {
        let env = Env::new(Grok.settings(), FakeHost::default());
        let value = json::parse(
            r#"{"config":{"creditUsagePercent":37.5,"currentPeriod":{"end":"2026-12-01T00:00:00Z"}},"subscription_tier":"SuperGrok"}"#,
        )
        .unwrap_or(Value::Null);
        let usage = Grok
            .windows(&env.ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan.as_deref(), Some("SuperGrok"));
        assert_eq!(usage.windows.len(), 1);
        let credits = &usage.windows[0];
        assert_eq!(credits.label, "Créditos");
        assert_eq!(credits.used_percent, 37.5);
        assert_eq!(credits.resets_at.as_deref(), Some("2026-12-01T00:00:00Z"));
        assert!(Grok.windows(&env.ctx(), &Value::Null, "en").is_err());
        let bare = json::parse(r#"{"credit_usage_percent":5}"#).unwrap_or(Value::Null);
        let usage = Grok.windows(&env.ctx(), &bare, "en").unwrap_or_default();
        assert_eq!(usage.windows[0].label, "Credits");
    }

    #[test]
    fn the_billing_call_is_a_json_get_and_an_api_key_has_no_plan_credits() {
        let env = Env::new(Grok.settings(), FakeHost::default());
        let call = Grok
            .limits(&env.ctx(), &signed_in())
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(
            call.url,
            "https://cli-chat-proxy.grok.com/v1/billing?format=credits"
        );
        assert_eq!(header(&call.headers, "authorization"), Some("Bearer a"));
        assert_eq!(header(&call.headers, "accept"), Some("application/json"));
        assert_eq!(
            call.headers.iter().filter(|(n, _)| n == "accept").count(),
            1
        );
        let config = keyed(" xai-1 ");
        assert_eq!(
            header(&Grok.headers(&env.ctx(), &config), "authorization"),
            Some("Bearer xai-1")
        );
        assert!(Grok.limits(&env.ctx(), &config).is_none());
    }
}
