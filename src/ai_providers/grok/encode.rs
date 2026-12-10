use super::Grok;
use super::catalog::{dials, known};
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::nearest;
use crate::ai_providers::wires::common::chosen;
use crate::ai_providers::wires::responses::cache_key;
use crate::ai_providers::wires::{Hooks, Wire};
use crate::obj;
use json::Value;
use sdk::{Config, Ctx, Model, Provider, Turn};

pub struct GrokHooks<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
}

impl Hooks for GrokHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Responses
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/responses".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Grok.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        turn: &Turn,
    ) -> Result<(), String> {
        cache_key(
            body,
            turn.intent
                .as_ref()
                .and_then(|intent| intent.key.as_deref()),
        );
        let name = body.text("model").to_string();
        let offered = chosen(model, body)
            .filter(|caps| caps.reasoning)
            .map(|caps| caps.reasoning_levels.clone())
            .unwrap_or_default();
        if offered.is_empty() && !dials(&name) {
            body.remove("reasoning");
            return Ok(());
        }
        let levels = if offered.is_empty() {
            known(&name)
        } else {
            offered
        };
        body.set("reasoning", obj! { "effort" => nearest(&levels, effort) });
        Ok(())
    }

    fn web_search(&self, _model: &str) -> Option<Value> {
        Some(obj! { "type" => "web_search" })
    }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::grok::testing::signed_in;
    use crate::ai_providers::grok::{Grok, ID};
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::support::host::{Env, FakeHost, encode, header, model_of, turn_of};
    use json::Value;
    use sdk::{Capabilities, Provider, Session, Turn};

    fn sent(model: &str, effort: &str, chosen: Option<&sdk::Model>) -> Value {
        encode(
            &Grok,
            &Env::new(Grok.settings(), FakeHost::default()),
            &turn_of(model, effort),
            chosen,
            &signed_in(),
        )
        .map(|request| request.body)
        .unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn turns_go_to_the_xai_responses_api_with_the_bearer() {
        let env = Env::new(Grok.settings(), FakeHost::default());
        let request = encode(&Grok, &env, &turn_of("model-1", "high"), None, &signed_in())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(request.url, "https://api.x.ai/v1/responses");
        assert_eq!(header(&request.headers, "authorization"), Some("Bearer a"));
        assert_eq!(request.body.text("model"), "model-1");
        assert_eq!(request.body.at("reasoning"), &Value::Null);
        assert_eq!(request.body.at("store"), &Value::Bool(false));
        assert!(Grok.retries_after_refresh(401));
        assert!(!Grok.retries_after_refresh(403));
    }

    #[test]
    fn the_body_carries_the_bare_model_and_xais_effort_alone() {
        assert_eq!(
            sent("grok-4.6", "high", None).at("reasoning").to_json(),
            r#"{"effort":"high"}"#
        );
        assert_eq!(
            sent("grok-4.3", "medium", None).at("reasoning").to_json(),
            r#"{"effort":"medium"}"#
        );
        for plain in ["grok-4.20-0309-non-reasoning", "grok-composer-2.5-fast"] {
            assert_eq!(sent(plain, "high", None).at("reasoning"), &Value::Null);
        }
    }

    #[test]
    fn the_highest_efforts_fall_to_what_the_family_accepts() {
        let effort = |model: &str, asked: &str| {
            sent(model, asked, None)
                .at("reasoning")
                .text("effort")
                .to_string()
        };
        assert_eq!(effort("grok-4.6", "max"), "xhigh");
        assert_eq!(effort("grok-4.6-fast", "xhigh"), "xhigh");
        assert_eq!(effort("grok-4.5", "xhigh"), "high");
        assert_eq!(effort("grok-4.3", "low"), "low");
    }

    #[test]
    fn the_catalogs_levels_win_over_the_known_families() {
        let model = model_of(
            ID,
            "grok-9",
            Capabilities {
                reasoning: true,
                reasoning_levels: vec!["medium".to_string(), "high".to_string()],
                ..Capabilities::default()
            },
        );
        assert_eq!(
            sent("grok-9", "low", Some(&model))
                .at("reasoning")
                .to_json(),
            r#"{"effort":"medium"}"#
        );
    }

    #[test]
    fn a_turn_with_a_conversation_key_names_its_cache() {
        let turn = Turn {
            ..turn_of("grok-4.6", "high")
        };
        let env = Env::new(Grok.settings(), FakeHost::default());
        let body = encode(&Grok, &env, &turn, None, &signed_in())
            .map(|request| request.body)
            .unwrap_or(Value::Null);
        assert_eq!(body.text("prompt_cache_key"), "conversation-1");
    }
}
