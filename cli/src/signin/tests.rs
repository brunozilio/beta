use super::{Signins, variable};
use json::Value;
use sdk::ports::Vault;
use sdk::{Config, Tokens};
use std::sync::Arc;
use testkit::{Lines, Memory, Shelf};

fn parsed(text: &str) -> Option<Value> {
    json::parse(text).ok()
}

fn token(access: &str) -> Config {
    Config {
        auth: Some(Tokens {
            access_token: access.to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    }
}

#[test]
fn a_stored_sign_in_joins_its_address_in_the_file_and_its_secret_in_the_vault() {
    let (vault, env) = (Shelf::default(), Memory::default());
    let secret = json::parse(r#"{"api_key":"sk"}"#).unwrap();
    vault.put("provider:lines", Some(&secret)).unwrap();
    let config = parsed(r#"{"providers":{"lines":{"base_url":"http://local"}}}"#);
    let signins = Signins::load(config.as_ref(), &vault, &env).unwrap();
    let lines = signins.instance(Arc::new(Lines)).unwrap();
    let got = lines.credentials.get().unwrap().unwrap();
    assert_eq!(
        (got.api_key.as_str(), got.base_url.as_str()),
        ("sk", "http://local")
    );
    assert!(!signins.migrated());
    assert!(signins.listed()[0].connected);
}

#[test]
fn secrets_found_in_the_file_win_move_to_the_vault_and_leave_the_file() {
    let (vault, env) = (Shelf::default(), Memory::default());
    let stale = json::parse(r#"{"auth":{"access_token":"stale"}}"#).unwrap();
    vault.put("provider:lines", Some(&stale)).unwrap();
    let config = parsed(
        r#"{"providers":{"lines":{"base_url":"http://local","auth":{"access_token":"tok"}}}}"#,
    );
    let signins = Signins::load(config.as_ref(), &vault, &env).unwrap();
    assert!(signins.migrated());
    let kept = vault.get("provider:lines").unwrap().unwrap().to_json();
    assert!(kept.contains("\"tok\""), "{kept}");
    let written = signins.providers().to_json();
    assert!(
        !written.contains("tok") && written.contains("http://local"),
        "{written}"
    );
}

#[test]
fn connecting_keeps_the_secret_apart_and_disconnecting_removes_it() {
    let (vault, env) = (Shelf::default(), Memory::default());
    let signins = Signins::load(None, &vault, &env).unwrap();
    let lines = signins.instance(Arc::new(Lines)).unwrap();
    assert!(!signins.listed()[0].connected);
    signins.connect("lines", token("a")).unwrap();
    assert!(signins.listed()[0].connected);
    assert!(vault.get("provider:lines").unwrap().is_some());
    lines.credentials.put(&token("renewed")).unwrap();
    let kept = vault.get("provider:lines").unwrap().unwrap().to_json();
    assert!(kept.contains("renewed"), "{kept}");
    assert!(!signins.providers().to_json().contains("renewed"));
    signins.disconnect("lines").unwrap();
    assert_eq!(vault.get("provider:lines"), Ok(None));
    assert_eq!(lines.credentials.get(), Ok(None));
}

#[test]
fn a_token_from_the_provider_s_variable_connects_it_without_ever_being_saved() {
    let (vault, env) = (Shelf::default(), Memory::default());
    env.set_var("LINES_TOKEN", "tok");
    let config = parsed(r#"{"settings":{"lines":{"token_variable":"LINES_TOKEN"}}}"#);
    let signins = Signins::load(config.as_ref(), &vault, &env).unwrap();
    let lines = signins.instance(Arc::new(Lines)).unwrap();
    assert!(signins.lent("lines") && signins.listed()[0].connected);
    lines.credentials.put(&token("renewed")).unwrap();
    let got = lines
        .credentials
        .get()
        .unwrap()
        .and_then(|config| config.auth);
    assert_eq!(
        got.map(|auth| auth.access_token),
        Some("renewed".to_string())
    );
    assert_eq!(vault.get("provider:lines"), Ok(None));
    assert_eq!(signins.providers().to_json(), "{}");
    signins.connect("lines", token("stored")).unwrap();
    let got = lines
        .credentials
        .get()
        .unwrap()
        .and_then(|config| config.auth);
    assert_eq!(
        got.map(|auth| auth.access_token),
        Some("stored".to_string())
    );
    signins.disconnect("lines").unwrap();
    assert_eq!(lines.credentials.get(), Ok(None));
}

#[test]
fn a_sign_in_variable_that_holds_none_stops_the_assembly_with_what_to_set() {
    let (vault, env) = (Shelf::default(), Memory::default());
    env.set_var(&variable("lines"), "{");
    let signins = Signins::load(None, &vault, &env).unwrap();
    let refused = signins.instance(Arc::new(Lines)).err().unwrap_or_default();
    assert!(refused.contains("holds no sign-in"), "{refused}");
}

#[test]
fn a_model_of_a_provider_not_connected_is_refused_naming_its_variable() {
    let (vault, env) = (Shelf::default(), Memory::default());
    let config = parsed(r#"{"settings":{"lines":{"key_variable":"LINES_KEY"}}}"#);
    let signins = Signins::load(config.as_ref(), &vault, &env).unwrap();
    signins.instance(Arc::new(Lines)).unwrap();
    let refused = signins.check("lines:m1").unwrap_err();
    assert!(refused.contains("or set LINES_KEY"), "{refused}");
    assert!(
        signins
            .check("nobody:m1")
            .unwrap_err()
            .contains("use one of: lines")
    );
    assert!(signins.check("m1").is_err());
    signins.connect("lines", token("a")).unwrap();
    assert_eq!(signins.check("lines:m1"), Ok(()));
}

#[test]
fn settings_start_from_the_provider_defaults_and_the_file_overrides_them() {
    let (vault, env) = (Shelf::default(), Memory::default());
    let config = parsed(r#"{"settings":{"lines":{"max_output_tokens":"64"}}}"#);
    let signins = Signins::load(config.as_ref(), &vault, &env).unwrap();
    assert_eq!(signins.setting("lines", "max_output_tokens"), "");
    let lines = signins.instance(Arc::new(Lines)).unwrap();
    assert_eq!(lines.settings.get("max_output_tokens"), "64");
    let fresh = Signins::load(None, &vault, &env).unwrap();
    let lines = fresh.instance(Arc::new(Lines)).unwrap();
    assert_eq!(lines.settings.get("max_output_tokens"), "1000");
}

#[test]
fn a_token_renewed_by_another_session_is_the_one_the_next_call_uses() {
    let (vault, env) = (Shelf::default(), Memory::default());
    let config = parsed(r#"{"providers":{"lines":{"base_url":"http://local"}}}"#);
    let first = json::parse(r#"{"auth":{"access_token":"a1","refresh_token":"r1"}}"#).unwrap();
    vault.put("provider:lines", Some(&first)).unwrap();
    let signins = Signins::load(config.as_ref(), &vault, &env).unwrap();
    let lines = signins.instance(Arc::new(Lines)).unwrap();
    let got = lines.credentials.get().unwrap().unwrap();
    assert_eq!(got.auth.unwrap().refresh_token, "r1");
    let rotated = json::parse(r#"{"auth":{"access_token":"a2","refresh_token":"r2"}}"#).unwrap();
    vault.put("provider:lines", Some(&rotated)).unwrap();
    let got = lines.credentials.get().unwrap().unwrap();
    assert_eq!(got.base_url, "http://local");
    let auth = got.auth.unwrap();
    assert_eq!(
        (auth.access_token.as_str(), auth.refresh_token.as_str()),
        ("a2", "r2")
    );
    assert_eq!(
        signins.config("lines").unwrap().auth.unwrap().refresh_token,
        "r2"
    );
}

#[test]
fn a_lent_sign_in_is_renewed_once_by_many_threads_and_only_in_memory() {
    let (vault, env) = (Shelf::default(), Memory::default());
    env.set_var("LINES_TOKEN", "old");
    let config = parsed(r#"{"settings":{"lines":{"token_variable":"LINES_TOKEN"}}}"#);
    let signins = Signins::load(config.as_ref(), &vault, &env).unwrap();
    let lines = signins.instance(Arc::new(Lines)).unwrap();
    let renewals = std::sync::atomic::AtomicUsize::new(0);
    let renew = |_: &Config| {
        renewals.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(20));
        Ok(token("new"))
    };
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let found = lines.credentials.renewed(&token("old"), &renew);
                assert!(found.is_ok_and(|found| found.config.access_token() == "new"));
            });
        }
    });
    assert_eq!(renewals.into_inner(), 1);
    assert_eq!(vault.get("provider:lines"), Ok(None));
}
