use super::{Bundle, State, state};
use json::Value;
use sdk::ports::Shell;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub const RECOMMENDATIONS: &str = "lsp_recommendations";
pub const IGNORED: &str = "lsp_recommendation_ignored";
pub const NEVER: &str = "lsp_never";
pub const IGNORED_CAP: u64 = 3;

#[derive(Default)]
struct Seen {
    touched: Vec<(String, String)>,
    settled: Vec<String>,
    shown: bool,
}

#[derive(Clone, Default)]
pub struct Touched(Arc<Mutex<Seen>>);

fn held(seen: &Mutex<Seen>) -> MutexGuard<'_, Seen> {
    seen.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Touched {
    pub fn touch(&self, language: &str, extension: &str) {
        let mut seen = held(&self.0);
        let known = seen.settled.iter().any(|each| each == language)
            || seen.touched.iter().any(|(each, _)| each == language);
        if !seen.shown && !known {
            seen.touched
                .push((language.to_string(), extension.to_string()));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Install,
    NotNow,
    Never,
    Disable,
    Ignored,
}

#[derive(Clone)]
pub struct Offer {
    pub bundle: Bundle,
    pub extension: String,
}

fn listed(config: &Value, key: &str) -> Vec<String> {
    let found = config
        .get(key)
        .and_then(Value::as_array)
        .unwrap_or_default();
    let names = found.iter().filter_map(Value::as_str);
    names.map(str::to_string).collect()
}

fn ignored(config: &Value) -> u64 {
    let count = config.get(IGNORED).and_then(Value::as_f64).unwrap_or(0.0);
    count.max(0.0) as u64
}

pub fn enabled(config: &Value) -> bool {
    !matches!(config.get(RECOMMENDATIONS), Some(Value::Bool(false)))
        && ignored(config) < IGNORED_CAP
}

pub fn recommend(
    touched: &Touched,
    bundles: &[Bundle],
    config: &Value,
    (home, shell): (&str, &dyn Shell),
) -> Option<Offer> {
    let mut seen = held(&touched.0);
    let candidates = std::mem::take(&mut seen.touched);
    if seen.shown || !enabled(config) {
        return None;
    }
    let never = listed(config, NEVER);
    for (language, extension) in candidates {
        seen.settled.push(language.clone());
        let Some(bundle) = bundles.iter().find(|each| each.language == language) else {
            continue;
        };
        if never.contains(&language) || state(bundle, config, home, shell) != State::Available {
            continue;
        }
        seen.shown = true;
        return Some(Offer {
            bundle: *bundle,
            extension,
        });
    }
    None
}

pub fn never(config: &Value, language: &str, on: bool) -> Value {
    let mut names = listed(config, NEVER);
    names.retain(|each| each != language);
    if on {
        names.push(language.to_string());
    }
    Value::Array(names.into_iter().map(Value::String).collect())
}

pub fn answered(config: &Value, language: &str, answer: Answer) -> Option<(&'static str, Value)> {
    match answer {
        Answer::Install | Answer::NotNow => None,
        Answer::Never => Some((NEVER, never(config, language, true))),
        Answer::Disable => Some((RECOMMENDATIONS, Value::Bool(false))),
        Answer::Ignored => Some((IGNORED, Value::Number((ignored(config) + 1) as f64))),
    }
}

#[cfg(test)]
mod tests {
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
}
