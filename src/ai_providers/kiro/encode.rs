use super::catalog::pick_effort;
use super::{ID, Kiro};
use crate::ai_providers::jv::Jv;
use crate::ai_providers::support::{bearer, pair, regional};
use crate::ai_providers::wires::{Hooks, Wire};
use json::Value;
use sdk::{Config, Ctx, Model, Provider, Turn};

pub fn region_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub fn region(ctx: &Ctx, arn: &str) -> String {
    let found = arn.split(':').nth(3).unwrap_or("");
    if region_name(found) {
        found.to_string()
    } else {
        ctx.settings.get("region").to_string()
    }
}

pub fn runtime(ctx: &Ctx, arn: &str) -> String {
    regional(ctx.settings.get("runtime_url"), &region(ctx, arn))
}

pub fn management(ctx: &Ctx, arn: &str) -> String {
    regional(ctx.settings.get("management_url"), &region(ctx, arn))
}

pub fn signed(ctx: &Ctx, token: &str, target: &str) -> Vec<(String, String)> {
    let agent = if target.starts_with("AmazonCodeWhispererStreamingService.") {
        ctx.settings.get("user_agent_streaming")
    } else {
        ctx.settings.get("user_agent_runtime")
    };
    vec![
        bearer(token),
        pair("content-type", "application/x-amz-json-1.0"),
        pair("x-amz-target", target),
        pair("user-agent", agent),
        pair("x-amz-user-agent", agent),
    ]
}

fn strip(message: &mut Value, ctx: &Ctx) {
    let Some(input) = message.field_mut("userInputMessage") else {
        return;
    };
    let Some(id) = input.at("modelId").as_str().map(str::to_string) else {
        return;
    };
    let prefix = format!("{ID}:");
    let bare = id.strip_prefix(&prefix).unwrap_or(&id).to_string();
    input.set("modelId", Value::String(bare));
    input.set(
        "origin",
        Value::String(ctx.settings.get("origin").to_string()),
    );
}

pub struct KiroHooks<'a, 'b> {
    pub ctx: &'a Ctx<'b>,
}

impl Hooks for KiroHooks<'_, '_> {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::EventStream
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        Kiro.headers(self.ctx, config)
    }

    fn shape(
        &self,
        model: Option<&Model>,
        body: &mut Value,
        effort: &str,
        _turn: &Turn,
    ) -> Result<(), String> {
        if let Some(state) = body.field_mut("conversationState") {
            if let Some(current) = state.field_mut("currentMessage") {
                strip(current, self.ctx);
            }
            if let Some(Value::Array(history)) = state.field_mut("history") {
                history.iter_mut().for_each(|each| strip(each, self.ctx));
            }
        }
        body.remove("output_config");
        pick_effort(model, body, effort);
        Ok(())
    }

    fn bind(&self, config: &Config, mut body: Value) -> Value {
        if config.auth.is_some() {
            body.set("profileArn", Value::String(config.account().to_string()));
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::kiro::Kiro;
    use crate::ai_providers::kiro::testing::{ARN, env, signed_in};
    use crate::ai_providers::support::host::{encode, header, turn_of};
    use crate::ai_providers::wires::testing::{assistant, text, user};
    use sdk::{Provider, Turn};

    const CHAT: &str = "AmazonCodeWhispererStreamingService.GenerateAssistantResponse";
    const STREAMING: &str = "aws-sdk-rust/1.10.0 ua/2.1 api/codewhispererstreaming/0.1.19636 os/macos lang/rust/1.94.1 md/appVersion-3.6.0 app/AmazonQ-For-CLI";
    const RUNTIME: &str = "aws-sdk-rust/1.10.0 ua/2.1 api/codewhispererruntime/0.1.19636 os/macos lang/rust/1.94.1 md/appVersion-3.6.0 app/AmazonQ-For-CLI";

    #[test]
    fn the_profile_arn_picks_the_region_of_both_services() {
        let env = env();
        assert_eq!(
            Kiro.base(&env.ctx(), &signed_in(ARN)),
            "https://runtime.eu-central-1.kiro.dev"
        );
        let call = Kiro
            .catalog(&env.ctx(), &signed_in(ARN), "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://management.eu-central-1.kiro.dev/");
        assert_eq!(
            Kiro.base(&env.ctx(), &signed_in("")),
            "https://runtime.us-east-1.kiro.dev"
        );
        let evil = signed_in("arn:aws:codewhisperer:evil.host/x:1:p");
        assert_eq!(
            Kiro.base(&env.ctx(), &evil),
            "https://runtime.us-east-1.kiro.dev"
        );
    }

    #[test]
    fn a_turn_names_the_bare_model_and_the_account() {
        let turn = Turn {
            messages: vec![
                user(vec![text("a")]),
                assistant(vec![text("b")]),
                user(vec![text("c")]),
            ],
            ..turn_of("kiro:claude-sonnet-4.5", "high")
        };
        let body = encode(&Kiro, &env(), &turn, None, &signed_in(ARN))
            .map(|request| request.body)
            .unwrap_or_else(|e| panic!("{e}"));
        let state = body.at("conversationState");
        let current = state.at("currentMessage").at("userInputMessage");
        assert_eq!(current.text("modelId"), "claude-sonnet-4.5");
        assert_eq!(current.text("origin"), "KIRO_CLI");
        let first = state.list("history")[0].at("userInputMessage");
        assert_eq!(first.text("modelId"), "claude-sonnet-4.5");
        assert_eq!(first.text("origin"), "KIRO_CLI");
        assert_eq!(body.text("profileArn"), ARN);
    }

    #[test]
    fn it_is_served_from_the_profiles_region_with_its_token() {
        let env = env();
        let config = signed_in(ARN);
        assert!(Kiro.check(&config).is_ok());
        assert!(Kiro.check(&signed_in("")).is_err());
        let headers = Kiro.headers(&env.ctx(), &config);
        assert_eq!(header(&headers, "authorization"), Some("Bearer a"));
        assert_eq!(header(&headers, "x-amz-target"), Some(CHAT));
        assert_eq!(header(&headers, "user-agent"), Some(STREAMING));
        assert_eq!(header(&headers, "x-amz-user-agent"), Some(STREAMING));
        let catalog = Kiro
            .catalog(&env.ctx(), &config, "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(header(&catalog.headers, "user-agent"), Some(RUNTIME));
        assert_eq!(
            header(&catalog.headers, "x-amz-target"),
            Some("KiroControlPlaneBearerService.ListAvailableModels")
        );
    }
}
