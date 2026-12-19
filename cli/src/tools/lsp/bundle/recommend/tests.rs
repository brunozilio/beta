use super::{Answer, Touched, answered, enabled, never, recommend};
use crate::tools::lsp::bundle::testing::{java, python};
use json::Value;
use testkit::Memory;

fn config(text: &str) -> Value {
    json::parse(text).unwrap()
}

fn offered(touched: &Touched, text: &str, shell: &Memory) -> Option<String> {
    let bundles = [java(), python()];
    let offer = recommend(touched, &bundles, &config(text), ("/home", shell));
    offer.map(|offer| format!("{} {}", offer.bundle.language, offer.extension))
}

#[test]
fn a_touched_file_of_a_bundled_server_not_installed_is_recommended_once_per_session() {
    let (touched, shell) = (Touched::default(), Memory::default());
    assert_eq!(offered(&touched, "{}", &shell), None);
    touched.touch("python", ".py");
    assert_eq!(
        offered(&touched, "{}", &shell).as_deref(),
        Some("python .py")
    );
    touched.touch("java", ".java");
    shell.output(0, "openjdk version \"21.0.2\"");
    assert_eq!(offered(&touched, "{}", &shell), None);
    assert!(shell.commands().is_empty());
}

#[test]
fn an_installed_server_is_skipped_and_the_next_touched_language_is_offered() {
    let (touched, shell) = (Touched::default(), Memory::default());
    touched.touch("python", ".pyi");
    touched.touch("java", ".java");
    shell.output(0, "openjdk version \"25\" 2025-09-16");
    let installed = r#"{"lsp":{"python":{"command":"/home/lsp/ty/1.3.0/ty/ty"}}}"#;
    assert_eq!(
        offered(&touched, installed, &shell).as_deref(),
        Some("java .java")
    );
}

#[test]
fn a_server_whose_runtime_is_missing_is_never_recommended() {
    let (touched, shell) = (Touched::default(), Memory::default());
    touched.touch("java", ".java");
    shell.output(0, "openjdk version \"17.0.9\"");
    assert_eq!(offered(&touched, "{}", &shell), None);
    touched.touch("java", ".java");
    assert_eq!(offered(&touched, "{}", &shell), None);
    assert_eq!(shell.commands().len(), 1);
}

#[test]
fn a_language_in_the_never_list_is_skipped() {
    let (touched, shell) = (Touched::default(), Memory::default());
    touched.touch("python", ".py");
    assert_eq!(
        offered(&touched, r#"{"lsp_never":["python"]}"#, &shell),
        None
    );
}

#[test]
fn disabled_recommendations_or_three_ignored_ones_stop_every_recommendation() {
    let shell = Memory::default();
    for text in [
        r#"{"lsp_recommendations":false}"#,
        r#"{"lsp_recommendation_ignored":3}"#,
    ] {
        let touched = Touched::default();
        touched.touch("python", ".py");
        assert_eq!(offered(&touched, text, &shell), None, "{text}");
    }
    assert!(enabled(&config(r#"{"lsp_recommendation_ignored":2}"#)));
    assert!(enabled(&config(r#"{"lsp_recommendations":true}"#)));
}

#[test]
fn an_ignored_dialog_counts_up_to_the_cap() {
    let mut saved = config("{}");
    for _ in 0..3 {
        assert!(enabled(&saved));
        let (key, value) = answered(&saved, "python", Answer::Ignored).unwrap();
        saved = Value::Object(vec![(key.to_string(), value)]);
    }
    assert_eq!(saved.to_json(), r#"{"lsp_recommendation_ignored":3}"#);
    assert!(!enabled(&saved));
}

#[test]
fn never_and_disable_are_kept_and_install_or_not_now_change_nothing() {
    let saved = config(r#"{"lsp_never":["java"]}"#);
    let (key, value) = answered(&saved, "python", Answer::Never).unwrap();
    assert_eq!(
        (key, value.to_json().as_str()),
        ("lsp_never", r#"["java","python"]"#)
    );
    let (key, value) = answered(&saved, "python", Answer::Disable).unwrap();
    assert_eq!((key, value), ("lsp_recommendations", Value::Bool(false)));
    assert_eq!(answered(&saved, "python", Answer::Install), None);
    assert_eq!(answered(&saved, "python", Answer::NotNow), None);
    assert_eq!(never(&saved, "java", false).to_json(), "[]");
    assert_eq!(never(&saved, "java", true).to_json(), r#"["java"]"#);
}
