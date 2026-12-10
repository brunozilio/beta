use super::Chatgpt;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::limits::{epoch, lasting, number, spanned, titled, window};
use crate::ai_providers::support::oauth::later;
use crate::ai_providers::support::{get, with_accept_json};
use crate::ai_providers::wires::expect_object;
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
mod tests {
    use crate::ai_providers::chatgpt::Chatgpt;
    use crate::ai_providers::chatgpt::testing::env;
    use crate::ai_providers::support::host::{Env, FakeHost, header, keyed, subscription};
    use json::Value;
    use sdk::{PlanLimits, Provider};

    #[test]
    fn both_windows_are_named_by_their_length_and_reset_at_their_epoch() {
        let value = json::parse(
            r#"{"plan_type":"pro","rate_limit":{"allowed":true,"primary_window":{"used_percent":42,"limit_window_seconds":18000,"reset_after_seconds":60,"reset_at":1795456800},"secondary_window":{"used_percent":10.5,"limit_window_seconds":604800,"reset_at":1795888800}}}"#,
        )
        .unwrap_or(Value::Null);
        let usage = Chatgpt
            .windows(&env().ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan.as_deref(), Some("Pro"));
        let shown: Vec<_> = usage
            .windows
            .iter()
            .map(|w| {
                (
                    w.id.as_str(),
                    w.label.as_str(),
                    w.used_percent,
                    w.resets_at.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            vec![
                (
                    "primary",
                    "Sessão (5 h)",
                    42.0,
                    Some("2026-11-23T18:00:00Z")
                ),
                ("secondary", "Semana", 10.5, Some("2026-11-28T18:00:00Z")),
            ]
        );
        assert_eq!(
            usage.windows[0].starts_at.as_deref(),
            Some("2026-11-23T13:00:00Z")
        );
    }

    #[test]
    fn a_missing_window_is_skipped_and_a_relative_reset_still_gives_an_instant() {
        let value = json::parse(
            r#"{"plan_type":null,"rate_limit":{"primary_window":{"used_percent":5,"limit_window_seconds":10800,"reset_after_seconds":30},"secondary_window":null}}"#,
        )
        .unwrap_or(Value::Null);
        let host = FakeHost::default().at(1_795_000_000_000);
        let env = Env::new(Chatgpt.settings(), host);
        let usage = Chatgpt
            .windows(&env.ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan, None);
        assert_eq!(usage.windows.len(), 1);
        assert_eq!(usage.windows[0].label, "3 h");
        assert!(usage.windows[0].resets_at.is_some());
        assert!(
            Chatgpt
                .windows(&env.ctx(), &Value::Array(Vec::new()), "en")
                .is_err()
        );
    }

    #[test]
    fn the_usage_call_carries_the_account_and_asks_for_json() {
        let env = env();
        let call = Chatgpt
            .limits(&env.ctx(), &subscription())
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://chatgpt.com/backend-api/wham/usage");
        assert_eq!(
            header(&call.headers, "chatgpt-account-id"),
            Some("account-1")
        );
        assert_eq!(header(&call.headers, "accept"), Some("application/json"));
        assert!(Chatgpt.limits(&env.ctx(), &keyed("sk-proj-1")).is_none());
    }
}
