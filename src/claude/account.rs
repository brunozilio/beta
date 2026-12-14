use super::Claude;
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::limits::{instant, lasting, number, spanned, window};
use builtin::ai_providers::support::with_accept_json;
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
        builtin::ai_providers::wires::expect_object(value, "Claude usage")?;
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
mod tests;
