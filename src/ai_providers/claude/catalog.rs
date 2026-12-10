use super::ID;
use super::encode::adaptive;
use crate::ai_providers::support::{EFFORTS, items, reasoning};
use crate::ai_providers::wires::catalog::{DEFAULT_FIELDS, model};
use json::Value;
use sdk::{Capabilities, Ctx, Model, Page};

fn dialed(name: &str) -> bool {
    adaptive(name) || name.starts_with("claude-opus-4-5")
}

pub fn page(value: &Value) -> Result<Page, String> {
    let models = items(value, "data")?
        .iter()
        .filter_map(|item| model(ID, item, &DEFAULT_FIELDS))
        .map(|mut found| {
            reasoning(&mut found, true);
            found
        })
        .collect();
    Ok(Page { models, next: None })
}

pub fn finish(ctx: &Ctx, models: Vec<Model>) -> Vec<Model> {
    if !models.is_empty() {
        return models;
    }
    ctx.settings
        .words("fallback_models")
        .iter()
        .map(|id| {
            let mut fallback = Model::new(ID, id, id);
            if dialed(id) {
                let levels = EFFORTS.iter().map(|level| (*level).to_string()).collect();
                fallback.capabilities = Some(Capabilities {
                    reasoning_levels: levels,
                    ..Capabilities::default()
                });
            }
            fallback
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::claude::Claude;
    use crate::ai_providers::claude::testing::env;
    use crate::ai_providers::support::host::{header, keyed, subscription};
    use json::Value;
    use sdk::{Config, Provider, Tokens};

    #[test]
    fn the_fallback_catalog_needs_a_valid_empty_answer_and_offers_efforts_only_where_claude_takes_them()
     {
        let env = env();
        let ctx = env.ctx();
        let page = Claude
            .page(
                &ctx,
                &subscription(),
                &json::parse(r#"{"data":[]}"#).unwrap_or(Value::Null),
            )
            .unwrap_or_default();
        let models = Claude.finish(&ctx, &subscription(), page.models);
        let listed: Vec<(String, usize)> = models
            .iter()
            .map(|m| {
                (
                    m.id.clone(),
                    m.capabilities
                        .as_ref()
                        .map_or(0, |c| c.reasoning_levels.len()),
                )
            })
            .collect();
        assert_eq!(
            listed,
            vec![
                ("claude:claude-opus-5-5".to_string(), 5),
                ("claude:claude-sonnet-5-5".to_string(), 5),
                ("claude:claude-haiku-5-5".to_string(), 5),
                ("claude:claude-fable-5-1".to_string(), 0),
            ]
        );
        assert!(
            Claude
                .page(&ctx, &subscription(), &Value::Object(Vec::new()))
                .is_err()
        );
    }

    #[test]
    fn each_api_key_lists_the_vendors_models_and_a_workspace_key_names_its_workspace() {
        let env = env();
        let call = Claude
            .catalog(&env.ctx(), &keyed("sk-ant-api03-1"), "")
            .unwrap_or_else(|| panic!("no call"));
        assert_eq!(call.url, "https://api.anthropic.com/v1/models?limit=1000");
        assert_eq!(
            header(&call.headers, "authorization"),
            Some("Bearer sk-ant-api03-1")
        );
        let scoped = Config {
            api_key: "sk-ant-admin-1".to_string(),
            auth: Some(Tokens {
                access_token: "sk-ant-admin-1".to_string(),
                account_id: "wrkspc_1".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert_eq!(
            header(
                &Claude.headers(&env.ctx(), &scoped),
                "anthropic-workspace-id"
            ),
            Some("wrkspc_1")
        );
    }
}
