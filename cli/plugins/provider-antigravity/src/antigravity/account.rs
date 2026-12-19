use super::Antigravity;
use super::encode::user_agent;
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::limits::{instant, number, window};
use builtin::ai_providers::support::{bearer, pair, root, text_field};
use builtin::ai_providers::wires::expect_object;
use builtin::obj;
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
mod tests;
