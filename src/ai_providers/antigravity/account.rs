use super::Antigravity;
use super::encode::user_agent;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::limits::{instant, number, window};
use crate::ai_providers::support::{bearer, pair, root, text_field};
use crate::ai_providers::wires::expect_object;
use crate::obj;
use json::Value;
use sdk::{Call, Config, Ctx, Plan, PlanLimits};

fn bucket(entry: &Value) -> Option<sdk::Window> {
    let quota = entry.at("quotaInfo");
    let remaining = number(quota.at("remainingFraction"))?;
    let id_text = entry.text("bucketId");
    let name = text_field(entry, "displayName").unwrap_or_else(|| id_text.to_string());
    let id = match id_text.trim() {
        "" => name.clone(),
        found => found.to_string(),
    };
    Some(window(
        &id,
        &name,
        (1.0 - remaining) * 100.0,
        instant(quota.at("resetTime")),
    ))
}

impl PlanLimits for Antigravity {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        if config.keyed() {
            return None;
        }
        Some(Call {
            url: format!(
                "{}/v1internal:retrieveUserQuotaSummary",
                root(config, ctx.settings.get("api"))
            ),
            headers: vec![
                bearer(config.access_token()),
                pair("content-type", "application/json"),
                pair("accept", "application/json"),
                pair("user-agent", &user_agent(ctx)),
            ],
            body: Some(obj! { "project" => config.account() }.to_json()),
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, _language: &str) -> Result<Plan, String> {
        expect_object(value, "Antigravity quota")?;
        let found = value
            .list("groups")
            .iter()
            .flat_map(|group| group.list("buckets"))
            .filter_map(bucket)
            .collect();
        Ok(Plan {
            plan: None,
            windows: found,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::antigravity::Antigravity;
    use crate::ai_providers::antigravity::testing::{env, signed_in};
    use crate::ai_providers::support::host::keyed;
    use json::Value;
    use sdk::PlanLimits;

    #[test]
    fn each_bucket_reports_the_share_of_its_quota_already_used() {
        let value = json::parse(
            r#"{"groups":[{"buckets":[{"bucketId":"gemini-pro","displayName":"Gemini Pro","quotaInfo":{"remainingFraction":0.75,"resetTime":"2026-11-29T00:00:00Z"}},{"bucketId":"unmetered","quotaInfo":{}}]}]}"#,
        )
        .unwrap_or(Value::Null);
        let usage = Antigravity
            .windows(&env().ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.windows.len(), 1);
        let first = &usage.windows[0];
        assert_eq!(
            (first.label.as_str(), first.used_percent),
            ("Gemini Pro", 25.0)
        );
        assert_eq!(first.resets_at.as_deref(), Some("2026-11-29T00:00:00Z"));
        assert!(
            Antigravity
                .windows(&env().ctx(), &Value::Array(Vec::new()), "pt-BR")
                .is_err()
        );
        let call = Antigravity
            .limits(&env().ctx(), &signed_in())
            .unwrap_or_else(|| panic!("no call"));
        assert!(call.url.ends_with("/v1internal:retrieveUserQuotaSummary"));
        assert!(Antigravity.limits(&env().ctx(), &keyed("AIza-1")).is_none());
    }
}
