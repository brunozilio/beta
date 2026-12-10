use super::Claude;
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::limits::{instant, lasting, number, spanned, window};
use crate::ai_providers::support::with_accept_json;
use json::Value;
use sdk::{Call, Config, Ctx, Plan, PlanLimits, Provider, Window};

const WEEK: i64 = 604_800;

const WINDOWS: [(&str, &str, i64); 4] = [
    ("five_hour", "", 18_000),
    ("seven_day", "", 604_800),
    ("seven_day_opus", "Opus", 604_800),
    ("seven_day_sonnet", "Sonnet", 604_800),
];

impl PlanLimits for Claude {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        if config.keyed() {
            return None;
        }
        let headers = with_accept_json(self.headers(ctx, config));
        Some(Call {
            url: ctx.settings.get("usage_url").to_string(),
            headers,
            body: None,
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        crate::ai_providers::wires::expect_object(value, "Claude usage")?;
        let mut found = Vec::new();
        for (id, family, length) in WINDOWS {
            let entry = value.at(id);
            let Some(used) = number(entry.at("utilization")) else {
                continue;
            };
            let shown = spanned(length, language);
            let label = if family.is_empty() {
                shown
            } else {
                format!("{shown} ({family})")
            };
            found.push(lasting(
                window(id, &label, used, instant(entry.at("resets_at"))),
                length,
            ));
        }
        found.extend(scoped(value, &found, language));
        Ok(Plan {
            plan: None,
            windows: found,
        })
    }
}

fn scoped(value: &Value, known: &[Window], language: &str) -> Vec<Window> {
    let listed = value.at("limits").as_array().unwrap_or_default();
    let week = spanned(WEEK, language);
    let mut found: Vec<Window> = Vec::new();
    for limit in listed {
        let used = number(limit.at("percent_precise")).or_else(|| number(limit.at("percent")));
        let Some(used) = used else {
            continue;
        };
        let (id, label) = match limit.text("kind") {
            "weekly_all" => ("seven_day".to_string(), week.clone()),
            "weekly_scoped" => {
                let scope = limit.at("scope");
                let name = scope.at("model").text("display_name");
                let name = if name.is_empty() {
                    scope.text("surface")
                } else {
                    name
                };
                if name.is_empty() {
                    continue;
                }
                let id = format!("seven_day_{}", name.to_lowercase().replace(' ', "_"));
                (id, format!("{week} ({name})"))
            }
            _ => continue,
        };
        let seen = known.iter().chain(&found).any(|each| each.id == id);
        if !seen {
            let reset = instant(limit.at("resets_at"));
            found.push(lasting(window(&id, &label, used, reset), WEEK));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::claude::Claude;
    use crate::ai_providers::claude::testing::env;
    use crate::ai_providers::support::host::{header, keyed, subscription};
    use json::Value;
    use sdk::PlanLimits;

    #[test]
    fn each_window_with_a_utilization_is_kept_and_nulls_are_skipped() {
        let value = json::parse(r#"{"five_hour":{"utilization":42.0,"resets_at":"2026-11-23T18:00:00.123+00:00"},"seven_day":{"utilization":10,"resets_at":null},"seven_day_opus":null,"seven_day_sonnet":{"utilization":null,"resets_at":"2026-11-28T00:00:00+00:00"},"extra_usage":{"is_enabled":false}}"#).unwrap_or(Value::Null);
        let env = env();
        let usage = Claude
            .windows(&env.ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan, None);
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
                    "five_hour",
                    "Sessão (5 h)",
                    42.0,
                    Some("2026-11-23T18:00:00.123Z")
                ),
                ("seven_day", "Semana", 10.0, None)
            ]
        );
        assert_eq!(
            usage.windows[0].starts_at.as_deref(),
            Some("2026-11-23T13:00:00.123Z")
        );
        assert!(
            Claude
                .windows(&env.ctx(), &Value::Array(Vec::new()), "pt-BR")
                .is_err()
        );
    }

    #[test]
    fn a_weekly_limit_scoped_to_a_model_is_listed_after_the_named_windows() {
        let value = json::parse(r#"{"five_hour":null,"seven_day":{"utilization":80.0,"resets_at":"2026-12-11T01:00:00+00:00"},"limits":[{"kind":"weekly_all","percent":80,"percent_precise":79.6,"resets_at":"2026-12-11T01:00:00+00:00","scope":null},{"kind":"weekly_scoped","percent":99,"percent_precise":99.1,"resets_at":"2026-12-11T01:00:00+00:00","scope":{"model":{"id":null,"display_name":"Fable"},"surface":null}},{"kind":"weekly_scoped","percent":5,"scope":{"model":null,"surface":null}}]}"#).unwrap_or(Value::Null);
        let usage = Claude
            .windows(&env().ctx(), &value, "pt-BR")
            .unwrap_or_default();
        let shown: Vec<_> = usage
            .windows
            .iter()
            .map(|w| (w.id.as_str(), w.label.as_str(), w.used_percent))
            .collect();
        assert_eq!(
            shown,
            vec![
                ("seven_day", "Semana", 80.0),
                ("seven_day_fable", "Semana (Fable)", 99.1)
            ]
        );
    }

    #[test]
    fn the_usage_call_asks_for_json_with_the_subscription_token_and_an_api_key_asks_nothing() {
        let env = env();
        let call = Claude
            .limits(&env.ctx(), &subscription())
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://api.anthropic.com/api/oauth/usage");
        assert_eq!(
            header(&call.headers, "authorization"),
            Some("Bearer access-1")
        );
        assert_eq!(header(&call.headers, "accept"), Some("application/json"));
        assert!(
            header(&call.headers, "anthropic-beta")
                .is_some_and(|beta| beta.contains("oauth-2025-04-20"))
        );
        assert!(
            Claude
                .limits(&env.ctx(), &keyed("sk-ant-api03-1"))
                .is_none()
        );
    }
}
