use super::encode::{management, signed};
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::EFFORTS;
use builtin::ai_providers::wires::catalog::positive;
use builtin::obj;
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
    let mut found = Model::new(crate::kiro::ID, id, if name.is_empty() { id } else { name });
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
mod tests;
