use super::Kiro;
use super::encode::{region, signed};
use crate::jv::{Jv, parse};
use crate::obj;
use crate::support::limits::{credits, epoch, instant, monthly, number, pick, titled, window};
use crate::support::{email, regional, text_field, with_accept_json};
use crate::wires::expect_object;
use json::Value;
use sdk::{Call, Config, Ctx, Plan, PlanLimits, Tokens, Window};

const USAGE: &str = "AmazonCodeWhispererService.GetUsageLimits";

fn moment(value: &Value) -> Option<String> {
    match value {
        Value::String(_) => instant(value),
        Value::Number(seconds) if seconds.is_finite() => epoch(seconds.floor() as i64),
        _ => None,
    }
}

fn amount(entry: &Value, key: &str) -> Option<f64> {
    number(entry.at(&format!("{key}WithPrecision"))).or_else(|| number(entry.at(key)))
}

fn named<'a>(given: &'a str, language: &str) -> &'a str {
    match given.trim().to_lowercase().as_str() {
        "" | "credit" | "credits" => credits(language),
        _ => given,
    }
}

fn shown(value: f64, language: &str) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        rounded
            .to_string()
            .replace('.', pick(language, [".", ",", ",", ",", ",", ","]))
    }
}

fn metered(
    id: &str,
    name: &str,
    entry: &Value,
    resets: Option<String>,
    language: &str,
) -> Option<Window> {
    let used = amount(entry, "currentUsage")?;
    let limit = amount(entry, "usageLimit").filter(|limit| *limit > 0.0)?;
    let (spent, most) = (shown(used, language), shown(limit, language));
    let of = pick(language, ["of", "de", "de", "sur", "von", "di"]);
    let label = format!("{name} · {spent} {of} {most}");
    Some(window(id, &label, used / limit * 100.0, resets))
}

fn extra(kind: &str, name: &str, at: usize, bonus: &Value, language: &str) -> Option<Window> {
    if bonus
        .at("status")
        .as_str()
        .is_some_and(|status| status != "ACTIVE")
    {
        return None;
    }
    let title = match bonus.at("displayName").as_str() {
        Some(given) => given.to_string(),
        None => {
            let said = ["bonus", "bono", "bônus", "bonus", "Bonus", "bonus"];
            format!("{name} {}", pick(language, said))
        }
    };
    metered(
        &format!("{kind}_bonus_{at}"),
        &title,
        bonus,
        moment(bonus.at("expiresAt")),
        language,
    )
}

fn breakdown(entry: &Value, reset: &Option<String>, language: &str) -> Vec<Window> {
    let kind = entry
        .at("resourceType")
        .as_str()
        .unwrap_or("usage")
        .to_lowercase();
    let given = entry
        .at("displayNamePlural")
        .as_str()
        .or_else(|| entry.at("displayName").as_str());
    let name = named(given.unwrap_or(""), language);
    let resets = moment(entry.at("nextDateReset")).or_else(|| reset.clone());
    let mut out = Vec::new();
    if let Some(main) = metered(&kind, name, entry, resets, language) {
        out.push(monthly(main));
    }
    let trial = entry.at("freeTrialInfo");
    if trial.at("freeTrialStatus").as_str() == Some("ACTIVE") {
        let said = [
            "free trial",
            "prueba gratuita",
            "teste gratuito",
            "essai gratuit",
            "kostenlose Testphase",
            "prova gratuita",
        ];
        let label = format!("{name} ({})", pick(language, said));
        let found = metered(
            &format!("{kind}_trial"),
            &label,
            trial,
            moment(trial.at("freeTrialExpiry")),
            language,
        );
        out.extend(found);
    }
    for (at, bonus) in entry.list("bonuses").iter().enumerate() {
        out.extend(extra(&kind, name, at, bonus, language));
    }
    out
}

fn plan(info: &Value) -> Option<String> {
    let title = info.text("subscriptionTitle").trim();
    if title.is_empty() {
        titled(info.at("type"))
    } else {
        Some(title.to_string())
    }
}

pub fn windows(value: &Value, language: &str) -> Result<Plan, String> {
    expect_object(value, "Kiro usage")?;
    let Some(list) = value.at("usageBreakdownList").as_array() else {
        return Err(
            "Kiro usage has no usageBreakdownList; check the provider's answer".to_string(),
        );
    };
    let reset = moment(value.at("nextDateReset"));
    Ok(Plan {
        plan: plan(value.at("subscriptionInfo")),
        windows: list
            .iter()
            .flat_map(|entry| breakdown(entry, &reset, language))
            .collect(),
    })
}

pub fn person(ctx: &Ctx, auth: &Tokens) -> (Option<String>, Option<String>) {
    let config = Config {
        auth: Some(auth.clone()),
        ..Config::default()
    };
    let Some(call) = Kiro.limits(ctx, &config) else {
        return (None, None);
    };
    let mut asked = parse(call.body.as_deref().unwrap_or("{}")).unwrap_or(Value::Null);
    asked.set("isEmailRequired", Value::Bool(true));
    let Ok(reached) = ctx.http.post(&call.url, &call.headers, &asked.to_json()) else {
        return (None, None);
    };
    let info = if reached.status == 200 {
        parse(&reached.body).map(|value| value.at("userInfo").clone())
    } else {
        None
    };
    let Some(info) = info else {
        return (None, None);
    };
    (email(info.text("email")), text_field(&info, "userId"))
}

impl PlanLimits for Kiro {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        let arn = config.account();
        let headers = with_accept_json(signed(ctx, config.access_token(), USAGE));
        Some(Call {
            url: regional(ctx.settings.get("q_url"), &region(ctx, arn)),
            headers,
            body: Some(
                obj! { "origin" => ctx.settings.get("origin"), "profileArn" => arn }.to_json(),
            ),
        })
    }

    fn windows(&self, _ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String> {
        windows(value, language)
    }
}

#[cfg(test)]
mod tests;
