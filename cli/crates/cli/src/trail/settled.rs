use super::Trail;
use json::Value;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use std::sync::{Arc, Mutex, PoisonError};

const CONNECTORS: &str = "connectors";
const PROVIDERS: &str = "providers";
const SHOWN: [&str; 2] = ["model", "effort"];

pub(super) struct Settled {
    trail: Arc<Trail>,
    before: Mutex<Value>,
}

pub(super) fn hook(trail: &Arc<Trail>) -> Box<dyn Hook> {
    Box::new(Settled::new(trail))
}

type Named = Vec<(String, Value)>;

fn named(config: &Value, section: &str) -> Named {
    let name = |each: &Value| each.get("name").and_then(Value::as_str).map(str::to_string);
    match config.get(section) {
        Some(Value::Object(fields)) => fields.clone(),
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(|each| Some((name(each)?, each.clone())))
            .collect(),
        _ => Vec::new(),
    }
}

fn find<'a>(all: &'a Named, name: &str) -> Option<&'a Value> {
    let found = all.iter().find(|(each, _)| each == name);
    found.map(|(_, value)| value)
}

impl Settled {
    pub(super) fn new(trail: &Arc<Trail>) -> Settled {
        Settled {
            trail: Arc::clone(trail),
            before: Mutex::new(Value::Null),
        }
    }

    pub(super) fn saved(&self, config: &Value, changed: bool) {
        let mut before = self.before.lock().unwrap_or_else(PoisonError::into_inner);
        let former = std::mem::replace(&mut *before, config.clone());
        if changed {
            self.changed(&former, config);
        }
    }

    fn linked(&self, (section, what): (&str, &str), before: &Value, after: &Value) {
        let (before, after) = (named(before, section), named(after, section));
        for (name, value) in &after {
            match find(&before, name) {
                None => self.trail.note("connect", &[(what, name)]),
                Some(old) if old != value => self.trail.note("reconnect", &[(what, name)]),
                Some(_) => {}
            }
        }
        for (name, _) in before
            .iter()
            .filter(|(name, _)| find(&after, name).is_none())
        {
            self.trail.note("disconnect", &[(what, name)]);
        }
    }

    fn changed(&self, before: &Value, after: &Value) {
        self.linked((CONNECTORS, "connector"), before, after);
        self.linked((PROVIDERS, "provider"), before, after);
        let fields = |value: &Value| value.as_object().unwrap_or_default().to_vec();
        let (old, new) = (fields(before), fields(after));
        let gone = old.iter().filter(|(key, _)| find(&new, key).is_none());
        for (key, value) in new.iter().chain(gone) {
            let linked = [CONNECTORS, PROVIDERS].contains(&key.as_str());
            if linked || find(&old, key) == find(&new, key) {
                continue;
            }
            let shown = value.as_str().filter(|_| SHOWN.contains(&key.as_str()));
            let fields = [("setting", key.as_str()), ("value", shown.unwrap_or(""))];
            self.trail.note("setting", &fields);
        }
    }
}

impl Hook for Settled {
    fn name(&self) -> &str {
        "audit"
    }

    fn event(&self) -> &str {
        "SettingsSaved"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::SettingsSaved { config, changed } = event {
            self.saved(config, *changed);
        }
        Ok(HookResult::default())
    }
}
