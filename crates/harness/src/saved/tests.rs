use super::Saved;
use json::Value;
use sdk::{Config, Setting};
use std::sync::Mutex;
use testkit::Shelf;

#[derive(Default)]
struct Files {
    vault: Shelf,
    kept: Mutex<Option<Value>>,
}

impl Files {
    fn configure(&self, text: &str) {
        *self.kept.lock().unwrap() = json::parse(text).ok();
    }

    fn config(&self) -> Option<Value> {
        self.kept.lock().unwrap().clone()
    }

    fn save_config(&self, config: &Value) -> Result<(), String> {
        *self.kept.lock().unwrap() = Some(config.clone());
        Ok(())
    }

    fn saved(&self) -> String {
        self.config()
            .map(|config| config.to_json())
            .unwrap_or_default()
    }
}

#[test]
fn a_missing_file_is_an_empty_configuration() {
    assert_eq!(Saved::load(None, &Shelf::default()), Ok(Saved::default()));
}

#[test]
fn a_pinned_model_and_effort_are_used_but_never_written() {
    let files = Files::default();
    files.configure(r#"{"model":"lines:m1","effort":"high"}"#);
    let mut saved = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    saved.pin("lines:m2", "low");
    saved.pin("lines:m3", "max");
    assert_eq!(
        (saved.model.as_str(), saved.effort.as_str()),
        ("lines:m3", "max")
    );
    let value = saved.value();
    assert_eq!(
        value.get("model").and_then(json::Value::as_str),
        Some("lines:m1")
    );
    assert_eq!(
        value.get("effort").and_then(json::Value::as_str),
        Some("high")
    );
}

#[test]
fn what_is_saved_is_what_loads_including_parts_this_code_does_not_edit() {
    let files = Files::default();
    let text = r#"{"model":"lines:m1","effort":"high","providers":{},
            "settings":{"lines":{"api":"http://local"}},
            "hooks":[{"on":"stop","command":"make check"}],
            "connectors":[{"name":"jira","url":"https://jira.test","token":"JIRA_TOKEN"}],
            "telemetry":{"endpoint":"http://localhost:4318"},
            "environment":["ORACLE_HOME"]}"#;
    files.configure(text);
    let mut saved = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    saved.connect(
        "lines",
        Config {
            api_key: "k".to_string(),
            ..Config::default()
        },
    );
    saved.keep_secrets(&files.vault).unwrap();
    files.save_config(&saved.value()).unwrap();
    let again = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    assert_eq!(again, saved);
    assert_eq!(again.hooks.len(), 1);
    assert!(files.saved().contains("JIRA_TOKEN"));
    assert!(files.saved().contains("localhost:4318"));
    assert!(files.saved().contains("ORACLE_HOME"));
    assert_eq!(again.connectors().len(), 1);
    saved.set_connectors(Vec::new());
    files.save_config(&saved.value()).unwrap();
    assert!(
        Saved::load(files.config().as_ref(), &files.vault)
            .unwrap()
            .connectors()
            .is_empty()
    );
    assert_eq!(
        again.config("lines").map(|config| config.api_key.as_str()),
        Some("k")
    );
}

#[test]
fn provider_secrets_in_config_json_win_move_to_the_vault_and_go_when_disconnected() {
    let files = Files::default();
    files.configure(
        r#"{"providers":{"lines":{"base_url":"http://local","auth":{"access_token":"tok"}}}}"#,
    );
    let saved = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    assert!(saved.secrets_in_config);
    let stale = json::parse(r#"{"auth":{"access_token":"stale"}}"#).unwrap();
    sdk::ports::Vault::put(&files.vault, "provider:lines", Some(&stale)).unwrap();
    let mut saved = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    saved.keep_secrets(&files.vault).unwrap();
    files.save_config(&saved.value()).unwrap();
    assert!(!files.saved().contains("tok"), "{}", files.saved());
    assert!(files.saved().contains("http://local"));
    let again = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    assert!(!again.secrets_in_config);
    let auth = again.config("lines").and_then(|config| config.auth.clone());
    assert_eq!(auth.map(|auth| auth.access_token), Some("tok".to_string()));
    saved.disconnect("lines");
    saved.keep_secrets(&files.vault).unwrap();
    assert_eq!(
        sdk::ports::Vault::get(&files.vault, "provider:lines"),
        Ok(None)
    );
}

#[test]
fn the_reminders_and_meter_settings_are_read_back_as_written_and_left_out_when_absent() {
    let files = Files::default();
    files.configure(r#"{"reminders":{"verify":false}}"#);
    let saved = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    files.save_config(&saved.value()).unwrap();
    assert!(files.saved().contains(r#""reminders":{"verify":false}"#));
    files.save_config(&Saved::default().value()).unwrap();
    assert!(!files.saved().contains("reminders") && !files.saved().contains("meter"));
    files.configure(r#"{"meter":false}"#);
    let saved = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    assert_eq!(saved.meter, Some(false));
    files.save_config(&saved.value()).unwrap();
    assert!(files.saved().contains(r#""meter":false"#));
}

#[test]
fn code_mode_is_kept_only_once_it_was_chosen() {
    let files = Files::default();
    files.save_config(&Saved::default().value()).unwrap();
    assert!(!files.saved().contains("code_mode"));
    files.configure(r#"{"code_mode":false}"#);
    let saved = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    assert_eq!(saved.code_mode, Some(false));
    files.save_config(&saved.value()).unwrap();
    assert!(files.saved().contains(r#""code_mode":false"#));
}

#[test]
fn a_section_this_code_does_not_know_survives_a_save_and_can_be_replaced() {
    let files = Files::default();
    files.configure(
        r#"{"model":"lines:m1","lsp":{"java":{"command":"jdtls","extensions":[".java"]}}}"#,
    );
    let mut saved = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    files.save_config(&saved.value()).unwrap();
    assert!(
        files.saved().contains(r#""lsp":{"java""#),
        "{}",
        files.saved()
    );
    let declined = json::parse(r#"["java"]"#).unwrap();
    saved.set_section("lsp_declined", Some(declined)).unwrap();
    saved.set_section("lsp", None).unwrap();
    files.save_config(&saved.value()).unwrap();
    let again = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    assert_eq!(again.section("lsp"), None);
    assert_eq!(
        again.section("lsp_declined").map(json::Value::to_json),
        Some(r#"["java"]"#.to_string())
    );
    assert!(saved.set_section("model", None).is_err());
}

#[test]
fn settings_start_from_the_provider_defaults_and_the_file_overrides_them() {
    let files = Files::default();
    files.configure(r#"{"settings":{"lines":{"api":"http://local"}}}"#);
    let saved = Saved::load(files.config().as_ref(), &files.vault).unwrap();
    let schema = [
        Setting {
            key: "api",
            default: "https://api",
        },
        Setting {
            key: "beta",
            default: "on",
        },
    ];
    let settings = saved.settings("lines", &schema);
    assert_eq!(
        (settings.get("api"), settings.get("beta")),
        ("http://local", "on")
    );
    assert_eq!(saved.settings("other", &schema).get("api"), "https://api");
}

#[test]
fn a_broken_hook_says_where_to_fix_it() {
    let files = Files::default();
    files.configure(r#"{"hooks":[{"on":"never","command":"x"}]}"#);
    let refused = Saved::load(files.config().as_ref(), &files.vault).unwrap_err();
    assert!(refused.contains("hooks in the configuration"), "{refused}");
}
