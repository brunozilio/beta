use super::{Choices, Role, Tiered, checked, role_key};
use json::Value;
use sdk::provider::Info;
use sdk::{
    Call, Choosing, Config, Ctx, EncodeInput, Event, Frame, Model, Models, Page, Pick, Provider,
    Refusal, Refused, Request, Setting, State,
};
use testkit::Lines;

struct Routed;

impl Provider for Routed {
    fn info(&self) -> Info {
        Info {
            id: "routed",
            ..Lines.info()
        }
    }

    fn settings(&self) -> &'static [Setting] {
        Lines.settings()
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        Lines.base(ctx, config)
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        Lines.headers(ctx, config)
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Lines.encode(ctx, input)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        Lines.frame(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        Lines.classify(refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Result<Option<Call>, String> {
        Lines.catalog(ctx, config, after)
    }

    fn page(&self, ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        Lines.page(ctx, config, value)
    }
}

fn picked(name: &str, config: &str, listed: &[&str]) -> Option<Pick> {
    let config = json::parse(config).unwrap();
    let models: Vec<Model> = listed
        .iter()
        .map(|id| Model::new("routed", id, id))
        .collect();
    let choosing = Choosing {
        config: &config,
        provider: &Routed,
        models: &models,
    };
    let tiered = |tier: &str, model: &str| Tiered {
        provider: "routed".to_string(),
        tier: tier.to_string(),
        model: model.to_string(),
    };
    let tiers = vec![
        tiered("small", "mini"),
        tiered("execute", "mid"),
        tiered("plan", "big"),
        tiered("audit", "big"),
    ];
    let roles = [Role {
        plugin: "flow".to_string(),
        name: "audit".to_string(),
    }];
    Choices::new(tiers).with_roles(&roles).pick(name, &choosing)
}

fn model(pick: Option<Pick>) -> Option<String> {
    pick.and_then(|pick| pick.model)
}

#[test]
fn a_model_the_person_chose_runs_its_agents_whatever_its_provider() {
    let config = r#"{"small_model":"routed:m9","execute_model":"other:m7"}"#;
    assert_eq!(
        model(picked("explore", config, &[])),
        Some("routed:m9".to_string())
    );
    assert_eq!(
        model(picked("haiku", config, &[])),
        Some("routed:m9".to_string())
    );
    assert_eq!(
        model(picked("sonnet", config, &["mid"])),
        Some("other:m7".to_string())
    );
    assert_eq!(
        model(picked("sonnet", r#"{"execute_model":"other:"}"#, &["mid"])),
        Some("routed:mid".to_string())
    );
}

#[test]
fn without_a_choice_the_provider_s_model_runs_only_when_the_account_lists_it() {
    assert_eq!(
        model(picked("plan", "{}", &["big"])),
        Some("routed:big".to_string())
    );
    assert_eq!(model(picked("plan", "{}", &["mini"])), None);
    assert_eq!(model(picked("main", "{}", &["big"])), None);
    assert_eq!(picked("opus", "{}", &[]), Some(Pick::default()));
}

#[test]
fn the_small_models_think_at_the_small_effort_and_names_it_does_not_know_are_model_ids() {
    let pick = picked("small", "{}", &[]).unwrap();
    assert_eq!(pick.effort.as_deref(), Some("low"));
    let pick = picked("explore", r#"{"small_effort":"medium"}"#, &[]).unwrap();
    assert_eq!(pick.effort.as_deref(), Some("medium"));
    assert_eq!(picked("audit", "{}", &[]).unwrap().effort, None);
    assert_eq!(picked("routed:m3", "{}", &[]), None);
}

#[test]
fn the_execute_model_and_a_role_think_at_the_effort_the_person_chose_or_their_agent_s_own() {
    let effort = |name: &str, config: &str| picked(name, config, &[]).unwrap().effort;
    let config = r#"{"execute_effort":"xhigh","audit_effort":"max"}"#;
    assert_eq!(effort("execute", config).as_deref(), Some("xhigh"));
    assert_eq!(effort("sonnet", config).as_deref(), Some("xhigh"));
    assert_eq!(effort("audit", config).as_deref(), Some("max"));
    assert_eq!(effort("execute", r#"{"execute_effort":""}"#), None);
    assert_eq!(effort("main", config), None);
}

#[test]
fn a_chosen_model_must_name_a_known_provider() {
    let known = ["routed", "lines"];
    assert_eq!(checked("", &known), Ok(()));
    assert_eq!(checked("routed:m1", &known), Ok(()));
    assert!(
        checked("routed", &known)
            .unwrap_err()
            .contains("not a model id")
    );
    assert!(
        checked("nowhere:m", &known)
            .unwrap_err()
            .contains("no provider named nowhere")
    );
}

#[test]
fn a_plugin_s_model_role_runs_the_model_the_person_chose_for_it_or_the_provider_s() {
    let config = r#"{"audit_model":"routed:m9"}"#;
    assert_eq!(
        model(picked("audit", config, &[])),
        Some("routed:m9".to_string())
    );
    assert_eq!(
        model(picked("audit", "{}", &["big"])),
        Some("routed:big".to_string())
    );
    assert_eq!(picked("audit", "{}", &[]), Some(Pick::default()));
    assert_eq!(picked("unheard", "{}", &[]), None);
}

#[test]
fn a_model_role_s_setting_is_its_name_and_model() {
    assert!(role_key("review_model"));
    assert!(role_key("audit_2_model"));
    assert!(role_key("review_effort"));
    assert!(!role_key("_effort"));
    assert!(!role_key("_model"));
    assert!(!role_key("Review_model"));
    assert!(!role_key("review"));
}
