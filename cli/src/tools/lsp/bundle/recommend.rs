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
mod tests;
