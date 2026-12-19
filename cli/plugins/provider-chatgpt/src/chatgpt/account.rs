use super::Chatgpt;
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::limits::{epoch, lasting, number, spanned, titled, window};
use builtin::ai_providers::support::oauth::later;
use builtin::ai_providers::support::{get, with_accept_json};
use builtin::ai_providers::wires::expect_object;
use json::Value;
use sdk::{Call, Config, Ctx, Plan, PlanLimits, Provider};

const USAGE: &str = "/wham/usage";
const WINDOWS: [(&str, &str); 2] = [
    ("primary_window", "primary"),
    ("secondary_window", "secondary"),
];

fn limit(ctx: &Ctx, id: &str, entry: &Value, language: &str) -> Option<sdk::Window> {
    let used = number(entry.at("used_percent"))?;
    let whole = |key: &str| {
        number(entry.at(key))
            .filter(|n| n.fract() == 0.0)
            .map(|n| n as i64)
    };
    let seconds = whole("limit_window_seconds").filter(|n| *n > 0);
    let label = seconds.map_or_else(|| id.to_string(), |seconds| spanned(seconds, language));
    let resets = whole("reset_at").and_then(epoch).or_else(|| {
        whole("reset_after_seconds").and_then(|seconds| later(ctx.clock.now_ms(), seconds))
    });
    let shaped = window(id, &label, used, resets);
    Some(seconds.map_or(shaped.clone(), |seconds| lasting(shaped, seconds)))
}

impl PlanLimits for Chatgpt {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        if config.keyed() {
            return None;
        }
        let headers = with_accept_json(self.headers(ctx, config));
        Some(get(config, ctx.settings.get("api"), headers, USAGE))
    }

    fn windows(&self, ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        expect_object(value, "ChatGPT usage")?;
        let found = WINDOWS
            .iter()
            .filter_map(|(key, id)| limit(ctx, id, value.at("rate_limit").at(key), language))
            .collect();
        Ok(Plan {
            plan: titled(value.at("plan_type")),
            windows: found,
        })
    }
}

#[cfg(test)]
mod tests;
