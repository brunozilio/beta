use super::encode::{management, signed};
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::EFFORTS;
use crate::ai_providers::wires::catalog::positive;
use crate::obj;
use json::Value;
use sdk::{Call, Capabilities, Config, Ctx, Model, Page};

const MODELS: &str = "KiroControlPlaneBearerService.ListAvailableModels";
const FIELDS: [&str; 2] = ["output_config", "reasoning"];

struct Thinking {
    adaptive: bool,
    levels: Vec<String>,
}

fn thinking(adaptive: bool, levels: &[&str]) -> Thinking {
    Thinking {
        adaptive,
        levels: levels.iter().map(|level| (*level).to_string()).collect(),
    }
}

fn declared(schema: &Value) -> Option<Thinking> {
    for field in FIELDS {
        let listed = schema
            .at("properties")
            .at(field)
            .at("properties")
            .at("effort")
            .at("enum");
        let Some(listed) = listed.as_array() else {
            continue;
        };
        let levels: Vec<String> = listed
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        if !levels.is_empty() {
            return Some(Thinking {
                adaptive: field == "output_config",
                levels,
            });
        }
    }
    None
}

fn leading(text: &str) -> Option<u64> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn known(model: &str) -> Option<Thinking> {
    let rest = model.strip_prefix("claude-")?;
    let family = ["opus-", "sonnet-"]
        .into_iter()
        .find(|each| rest.starts_with(each))?;
    let mut parts = rest[family.len()..].split('.');
    let major = leading(parts.next().unwrap_or(""))?;
    let minor = match parts.next() {
        None => 0,
        Some(second) => leading(second)?,
    };
    if major == 4 && minor == 6 {
        return Some(thinking(true, &["low", "medium", "high", "max"]));
    }
    if (major == 4 && minor >= 7) || major >= 5 {
        return Some(thinking(true, &EFFORTS));
    }
    None
}

fn chosen(levels: &[String], effort: &str) -> String {
    let asked = EFFORTS
        .iter()
        .position(|known| *known == effort)
        .unwrap_or(1);
    EFFORTS[..=asked]
        .iter()
        .rev()
        .find(|level| levels.iter().any(|given| given == *level))
        .map(|level| (*level).to_string())
        .or_else(|| {
            levels
                .iter()
                .find(|given| EFFORTS.contains(&given.as_str()))
                .cloned()
        })
        .or_else(|| levels.first().cloned())
        .unwrap_or_default()
}

pub fn pick_effort(model: Option<&Model>, body: &mut Value, effort: &str) {
    let Some(model) = model else {
        return;
    };
    let bare = model.bare_id();
    let listed = model
        .capabilities
        .as_ref()
        .filter(|caps| !caps.reasoning_levels.is_empty())
        .map(|caps| Thinking {
            adaptive: caps.adaptive_thinking,
            levels: caps.reasoning_levels.clone(),
        });
    let Some(caps) = listed.or_else(|| known(bare)) else {
        return;
    };
    if bare == "auto" {
        return;
    }
    let field = if caps.adaptive {
        "output_config"
    } else {
        "reasoning"
    };
    let picked = obj! { "effort" => chosen(&caps.levels, effort) };
    body.set(
        "additionalModelRequestFields",
        Value::Object(vec![(field.to_string(), picked)]),
    );
}

fn model_of(item: &Value) -> Option<Model> {
    let id = item.text("modelId").trim();
    if id.is_empty() {
        return None;
    }
    let name = item.text("modelName").trim();
    let mut found = Model::new(
        crate::ai_providers::kiro::ID,
        id,
        if name.is_empty() { id } else { name },
    );
    let limits = item.at("tokenLimits");
    found.window = positive(limits.at("maxInputTokens"));
    let thinks = declared(item.at("additionalModelRequestFieldsSchema")).or_else(|| known(id));
    let mut caps = Capabilities {
        max_output_tokens: positive(limits.at("maxOutputTokens")),
        ..Capabilities::default()
    };
    if let Some(thinks) = thinks {
        caps.reasoning = true;
        caps.adaptive_thinking = thinks.adaptive;
        caps.reasoning_levels = thinks.levels;
    }
    found.capabilities = Some(caps);
    Some(found)
}

pub fn page(value: &Value) -> Option<Page> {
    let listed = value.at("models").as_array()?;
    let next = value
        .at("nextToken")
        .as_str()
        .filter(|token| !token.is_empty())
        .map(str::to_string);
    Some(Page {
        models: listed.iter().filter_map(model_of).collect(),
        next,
    })
}

pub fn call(ctx: &Ctx, config: &Config, after: &str) -> Call {
    let arn = config.account();
    let mut body = obj! { "origin" => ctx.settings.get("origin"), "profileArn" => arn };
    if !after.is_empty() {
        body.set("nextToken", Value::String(after.to_string()));
    }
    Call {
        url: format!("{}/", management(ctx, arn)),
        headers: signed(ctx, config.access_token(), MODELS),
        body: Some(body.to_json()),
    }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::kiro::testing::{ARN, env, json_of, signed_in};
    use crate::ai_providers::kiro::{ID, Kiro};
    use crate::ai_providers::support::host::{encode, model_of, turn_of};
    use json::Value;
    use sdk::{Capabilities, Config, Provider};

    const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

    fn listed(text: &str) -> Vec<sdk::Model> {
        Kiro.page(&env().ctx(), &signed_in(ARN), &json_of(text))
            .map(|page| page.models)
            .unwrap_or_default()
    }

    fn levels(model: &sdk::Model) -> Vec<String> {
        model
            .capabilities
            .as_ref()
            .map(|caps| caps.reasoning_levels.clone())
            .unwrap_or_default()
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|each| (*each).to_string()).collect()
    }

    fn sent(chosen: &sdk::Model, effort: &str) -> Value {
        let body = encode(
            &Kiro,
            &env(),
            &turn_of(chosen.bare_id(), effort),
            Some(chosen),
            &signed_in(ARN),
        )
        .map(|request| request.body)
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(body.at("output_config"), &Value::Null);
        body.at("additionalModelRequestFields").clone()
    }

    fn model(id: &str) -> sdk::Model {
        model_of(ID, id, Capabilities::default())
    }

    fn schema(field: &str, found: &[&str]) -> String {
        let listed: Vec<String> = found.iter().map(|level| format!("\"{level}\"")).collect();
        format!(
            r#"{{"properties":{{"{field}":{{"properties":{{"effort":{{"enum":[{}]}}}}}}}}}}"#,
            listed.join(",")
        )
    }

    #[test]
    fn a_turn_asks_a_thinking_model_for_its_effort_beside_the_conversation() {
        assert_eq!(
            sent(&model("claude-opus-4.6"), "xhigh").to_json(),
            r#"{"output_config":{"effort":"high"}}"#
        );
        assert_eq!(sent(&model("claude-sonnet-4.5"), "high"), Value::Null);
    }

    #[test]
    fn each_tier_model_takes_the_effort_its_agent_asks_for_or_none_it_cannot_take() {
        let routing = Kiro.routing();
        let tier = |wanted: &str| {
            let found = routing.tier_models.iter().find(|(name, _)| *name == wanted);
            model(found.map_or("", |(_, id)| *id))
        };
        assert_eq!(tier("execute").bare_id(), "claude-sonnet-5.5");
        assert_eq!(
            sent(&tier("execute"), "medium").to_json(),
            r#"{"output_config":{"effort":"medium"}}"#
        );
        assert_eq!(
            sent(&tier("plan"), "high").to_json(),
            r#"{"output_config":{"effort":"high"}}"#
        );
        assert_eq!(sent(&tier("explore"), "low"), Value::Null);
    }

    #[test]
    fn a_page_lists_ids_names_and_limits() {
        let page = Kiro
            .page(
                &env().ctx(),
                &Config::default(),
                &json_of(
                    r#"{"defaultModel":{"modelId":"auto"},"models":[{"modelId":"auto","modelName":"auto","tokenLimits":{"maxInputTokens":1000000,"maxOutputTokens":64000}},{"modelId":"glm-5","modelName":"glm-5","tokenLimits":{"maxInputTokens":200000}},{"modelName":"nameless"}],"nextToken":"n2"}"#,
                ),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        let ids: Vec<&str> = page.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, vec!["kiro:auto", "kiro:glm-5"]);
        assert_eq!(page.models[0].window, Some(1_000_000));
        assert_eq!(
            page.models[0]
                .capabilities
                .as_ref()
                .and_then(|c| c.max_output_tokens),
            Some(64_000)
        );
        assert_eq!(page.next.as_deref(), Some("n2"));
        assert!(
            Kiro.page(&env().ctx(), &Config::default(), &json_of("{}"))
                .is_err()
        );
    }

    #[test]
    fn the_catalog_offers_the_efforts_each_model_accepts() {
        let declared = schema("output_config", &["low", "medium", "high", "max"]);
        let models = listed(&format!(
            r#"{{"models":[{{"modelId":"claude-opus-4.6","additionalModelRequestFieldsSchema":{declared}}},{{"modelId":"claude-opus-4.8"}},{{"modelId":"claude-sonnet-4.5"}},{{"modelId":"claude-haiku-4.5"}},{{"modelId":"auto"}}]}}"#
        ));
        assert_eq!(
            levels(&models[0]),
            strings(&["low", "medium", "high", "max"])
        );
        assert_eq!(levels(&models[1]), strings(&EFFORTS));
        assert!(models[2..].iter().all(|each| levels(each).is_empty()));
    }

    #[test]
    fn the_request_names_the_cli_the_account_and_the_page() {
        let env = env();
        let body = |after: &str| {
            let call = Kiro
                .catalog(&env.ctx(), &signed_in("arn:p"), after)
                .unwrap_or_else(|| panic!("no call"));
            json_of(call.body.as_deref().unwrap_or("{}"))
        };
        assert_eq!(
            body("").to_json(),
            r#"{"origin":"KIRO_CLI","profileArn":"arn:p"}"#
        );
        assert_eq!(body("n2").text("nextToken"), "n2");
    }

    #[test]
    fn each_effort_goes_to_the_output_config_of_a_claude_model() {
        for effort in EFFORTS {
            let wanted = format!(r#"{{"output_config":{{"effort":"{effort}"}}}}"#);
            assert_eq!(sent(&model("claude-opus-4.8"), effort).to_json(), wanted);
        }
    }

    #[test]
    fn an_effort_the_model_lacks_falls_to_the_next_one_below() {
        let sonnet = model("claude-sonnet-4.6");
        assert_eq!(
            sent(&sonnet, "xhigh").to_json(),
            r#"{"output_config":{"effort":"high"}}"#
        );
        assert_eq!(
            sent(&sonnet, "max").to_json(),
            r#"{"output_config":{"effort":"max"}}"#
        );
    }

    #[test]
    fn the_schema_of_the_catalog_names_the_field_and_the_levels() {
        let gpt = schema(
            "reasoning",
            &["none", "low", "medium", "high", "xhigh", "max"],
        );
        let opus = r#"{"properties":{"output_config":{"properties":{"effort":{"enum":["low","high"]}}},"thinking":{"properties":{"type":{"enum":["adaptive","disabled"]}}}}}"#;
        let models = listed(&format!(
            r#"{{"models":[{{"modelId":"gpt-5.6-sol","additionalModelRequestFieldsSchema":{gpt}}},{{"modelId":"claude-opus-5","additionalModelRequestFieldsSchema":{opus}}},{{"modelId":"glm-5","additionalModelRequestFieldsSchema":{{"properties":{{}}}}}}]}}"#
        ));
        assert_eq!(
            sent(&models[0], "low").to_json(),
            r#"{"reasoning":{"effort":"low"}}"#
        );
        assert_eq!(
            sent(&models[1], "medium").to_json(),
            r#"{"output_config":{"effort":"low"}}"#
        );
        let plain = models[2].capabilities.clone().unwrap_or_default();
        assert!(!plain.reasoning && plain.reasoning_levels.is_empty());
    }

    #[test]
    fn models_without_effort_controls_get_no_extra_fields() {
        for id in [
            "claude-sonnet-4.5",
            "claude-haiku-4.5",
            "auto",
            "glm-5",
            "claude-opus-4.1",
        ] {
            assert_eq!(sent(&model(id), "high"), Value::Null, "{id}");
        }
        let unchosen = encode(&Kiro, &env(), &turn_of("m", "high"), None, &signed_in(ARN))
            .map(|request| request.body)
            .unwrap_or(Value::Null);
        assert_eq!(unchosen.at("output_config"), &Value::Null);
        assert_eq!(unchosen.at("additionalModelRequestFields"), &Value::Null);
    }

    #[test]
    fn the_known_claude_families_read_their_version() {
        let ids = [
            "claude-opus-4.6",
            "claude-opus-5",
            "claude-sonnet-5.5",
            "claude-sonnet-4.5",
            "claude-haiku-5",
        ];
        let body: Vec<String> = ids
            .iter()
            .map(|id| format!(r#"{{"modelId":"{id}"}}"#))
            .collect();
        let found: Vec<Vec<String>> = listed(&format!(r#"{{"models":[{}]}}"#, body.join(",")))
            .iter()
            .map(levels)
            .collect();
        assert_eq!(found[0], strings(&["low", "medium", "high", "max"]));
        assert_eq!(found[1], strings(&EFFORTS));
        assert_eq!(found[2], strings(&EFFORTS));
        assert!(found[3].is_empty() && found[4].is_empty());
    }
}
