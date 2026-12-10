use super::Kiro;
use super::encode::{region, signed};
use crate::jv::{Jv, parse};
use crate::obj;
use crate::support::limits::{epoch, instant, monthly, number, pick, titled, window};
use crate::support::{pair, regional, text_field};
use crate::wires::expect_object;
use json::Value;
use sdk::{Account, Call, Config, Ctx, Plan, PlanLimits, Tokens, Window};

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

fn shown(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        rounded.to_string()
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
    let (spent, most) = (shown(used), shown(limit));
    let label = pick(
        language,
        &format!("{name} · {spent} of {most}"),
        &format!("{name} · {spent} de {most}"),
        &format!("{name} · {spent} de {most}"),
    )
    .to_string();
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
        None => pick(
            language,
            &format!("{name} bonus"),
            &format!("{name} bono"),
            &format!("{name} bônus"),
        )
        .to_string(),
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
    let name = entry
        .at("displayNamePlural")
        .as_str()
        .or_else(|| entry.at("displayName").as_str())
        .map_or_else(
            || pick(language, "Credits", "Créditos", "Créditos").to_string(),
            str::to_string,
        );
    let resets = moment(entry.at("nextDateReset")).or_else(|| reset.clone());
    let mut out = Vec::new();
    if let Some(main) = metered(&kind, &name, entry, resets, language) {
        out.push(monthly(main));
    }
    let trial = entry.at("freeTrialInfo");
    if trial.at("freeTrialStatus").as_str() == Some("ACTIVE") {
        let label = pick(
            language,
            &format!("{name} (free trial)"),
            &format!("{name} (prueba gratuita)"),
            &format!("{name} (teste gratuito)"),
        )
        .to_string();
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
        out.extend(extra(&kind, &name, at, bonus, language));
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
    let email =
        text_field(&info, "email").filter(|email| email.contains('@') && email.len() <= 254);
    (email, text_field(&info, "userId"))
}

impl PlanLimits for Kiro {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call> {
        let arn = config.account();
        let mut headers = signed(ctx, config.access_token(), USAGE);
        headers.retain(|(name, _)| name != "accept");
        headers.push(pair("accept", "application/json"));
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

impl Account for Kiro {
    fn account_key(&self, config: &Config) -> Option<String> {
        config.auth.as_ref().and_then(|auth| auth.subject.clone())
    }

    fn account_name(&self, shown: &str) -> String {
        if shown.starts_with("arn:") {
            let rest = shown.split(':').skip(5).collect::<Vec<_>>().join(":");
            if !rest.is_empty() {
                return rest;
            }
        }
        shown.to_string()
    }
}

#[cfg(test)]
mod tests {
    use crate::jv::Jv;
    use crate::kiro::Kiro;
    use crate::kiro::testing::{
        ORGANIZATION, SIGNED_ARN, answer, auth_of, env, json_of, organization, signed, signed_in,
    };
    use crate::support::host::{Env, header};
    use sdk::{Account, Config, PlanLimits, Tokens};

    fn answered(info: (u16, &str)) -> (Tokens, Env) {
        let body =
            format!(r#"{{"accessToken":"a","refreshToken":"r","profileArn":"{SIGNED_ARN}"}}"#);
        let (config, env) = signed(
            &[(200, &body), info],
            &[("/oauth/callback", "login_option=google&code=c&state=r2x32")],
        );
        (auth_of(config), env)
    }

    #[test]
    fn credits_trial_and_bonus_each_become_a_window_with_their_own_reset() {
        let value = json_of(
            r#"{"daysUntilReset":7,"nextDateReset":1795456800.0,"subscriptionInfo":{"subscriptionTitle":"KIRO PRO+","type":"Q_DEVELOPER_STANDALONE_PRO_PLUS"},"usageBreakdownList":[{"resourceType":"CREDIT","displayName":"Credit","displayNamePlural":"Credits","currentUsage":412,"currentUsageWithPrecision":412.5,"usageLimit":2000,"usageLimitWithPrecision":2000.0,"freeTrialInfo":{"freeTrialStatus":"ACTIVE","currentUsageWithPrecision":50.0,"usageLimitWithPrecision":500.0,"freeTrialExpiry":1795888800},"bonuses":[{"displayName":"Welcome bonus","currentUsage":10,"usageLimit":100,"expiresAt":"2026-12-01T00:00:00Z","status":"ACTIVE"},{"displayName":"Old bonus","currentUsage":1,"usageLimit":10,"status":"EXPIRED"}]}]}"#,
        );
        let usage = Kiro
            .windows(&env().ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan.as_deref(), Some("KIRO PRO+"));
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
                    "credit",
                    "Credits · 412.5 de 2000",
                    20.625,
                    Some("2026-11-23T18:00:00Z")
                ),
                (
                    "credit_trial",
                    "Credits (teste gratuito) · 50 de 500",
                    10.0,
                    Some("2026-11-28T18:00:00Z")
                ),
                (
                    "credit_bonus_0",
                    "Welcome bonus · 10 de 100",
                    10.0,
                    Some("2026-12-01T00:00:00Z")
                ),
            ]
        );
        assert_eq!(
            usage.windows[0].starts_at.as_deref(),
            Some("2026-10-23T18:00:00Z")
        );
    }

    #[test]
    fn a_breakdown_without_a_limit_is_skipped_and_the_plan_falls_back_to_the_type() {
        let value = json_of(
            r#"{"subscriptionInfo":{"type":"Q_DEVELOPER_STANDALONE_FREE"},"usageBreakdownList":[{"resourceType":"AGENTIC_REQUEST","currentUsage":3,"usageLimit":0},{"resourceType":"AGENTIC_REQUEST","displayNamePlural":"Requests","currentUsage":30,"usageLimit":50,"nextDateReset":"2026-12-01T00:00:00Z"}]}"#,
        );
        let usage = Kiro
            .windows(&env().ctx(), &value, "pt-BR")
            .unwrap_or_default();
        assert_eq!(usage.plan.as_deref(), Some("Q DEVELOPER STANDALONE FREE"));
        assert_eq!(usage.windows.len(), 1);
        assert_eq!(usage.windows[0].label, "Requests · 30 de 50");
        assert!((usage.windows[0].used_percent - 60.0).abs() < 1e-9);
        assert!(
            Kiro.windows(&env().ctx(), &json_of(r#"{"message":"nope"}"#), "pt-BR")
                .is_err()
        );
    }

    #[test]
    fn the_usage_call_goes_to_the_profile_region_with_the_usage_target() {
        let arn = "arn:aws:codewhisperer:eu-central-1:1:profile/X";
        let call = Kiro
            .limits(&env().ctx(), &signed_in(arn))
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://q.eu-central-1.amazonaws.com/");
        assert_eq!(
            header(&call.headers, "x-amz-target"),
            Some("AmazonCodeWhispererService.GetUsageLimits")
        );
        assert_eq!(header(&call.headers, "accept"), Some("application/json"));
        assert_eq!(
            json_of(call.body.as_deref().unwrap_or("{}")).text("profileArn"),
            arn
        );
    }

    #[test]
    fn the_account_is_shown_by_its_email_which_a_refresh_keeps() {
        let (tokens, env) = answered((
            200,
            r#"{"userInfo":{"email":"ana@example.com","userId":"u"}}"#,
        ));
        assert_eq!(tokens.email.as_deref(), Some("ana@example.com"));
        let asked = env.host.sent.borrow()[1].clone();
        assert_eq!(asked.url, "https://q.us-east-1.amazonaws.com/");
        assert_eq!(
            header(&asked.headers, "x-amz-target"),
            Some("AmazonCodeWhispererService.GetUsageLimits")
        );
        assert_eq!(
            json_of(&asked.body).to_json(),
            format!(
                r#"{{"origin":"KIRO_CLI","profileArn":"{SIGNED_ARN}","isEmailRequired":true}}"#
            )
        );
        let renewed = answer(200, r#"{"accessToken":"b"}"#, Some(&tokens)).unwrap_or_default();
        assert_eq!(renewed.email.as_deref(), Some("ana@example.com"));
        assert_eq!(renewed.account_id, SIGNED_ARN);
        for auth in [tokens, renewed] {
            let config = Config {
                auth: Some(auth),
                ..Config::default()
            };
            assert_eq!(Kiro.account_key(&config).as_deref(), Some("u"));
        }
    }

    #[test]
    fn two_people_on_the_shared_profile_are_told_apart_without_an_email() {
        let key = |info: (u16, &str)| {
            let config = Config {
                auth: Some(answered(info).0),
                ..Config::default()
            };
            Kiro.account_key(&config)
        };
        let found: Vec<Option<String>> = ["u-1", "u-2"]
            .iter()
            .map(|id| key((200, &format!(r#"{{"userInfo":{{"userId":"{id}"}}}}"#))))
            .collect();
        assert_eq!(
            found,
            vec![Some("u-1".to_string()), Some("u-2".to_string())]
        );
        assert_eq!([key((403, "")), key((200, "{}"))], [None, None]);
    }

    #[test]
    fn without_an_email_the_account_is_kept_by_its_profile_and_shown_by_the_short_name() {
        for info in [
            (403, ""),
            (200, "{}"),
            (200, r#"{"userInfo":{"email":"none"}}"#),
            (200, "not json"),
        ] {
            let (tokens, _) = answered(info);
            assert_eq!(tokens.email, None);
            assert_eq!(tokens.account_id, SIGNED_ARN);
        }
        assert_eq!(auth_of(organization(ORGANIZATION).0).email, None);
        assert_eq!(Kiro.account_name(SIGNED_ARN), "profile/ABCDEF");
        for kept in ["ana@example.com", "arn:short", ""] {
            assert_eq!(Kiro.account_name(kept), kept);
        }
    }
}
