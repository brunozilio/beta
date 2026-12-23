use json::Value;
use sdk::Past;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use toolbox::screens::screen;

const AFTER: &str = "PostToolUse";
const STOP: &str = "Stop";

type Owed = Arc<Mutex<HashMap<String, String>>>;

struct Evidence {
    event: &'static str,
    owed: Owed,
}

pub fn hooks() -> Vec<Arc<dyn Hook>> {
    let owed = Owed::default();
    let hook = |event| -> Arc<dyn Hook> {
        let owed = Arc::clone(&owed);
        Arc::new(Evidence { event, owed })
    };
    vec![hook(AFTER), hook(STOP)]
}

fn listed<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    match value.get(key) {
        Some(Value::Array(given)) => given,
        _ => &[],
    }
}

fn lacking(cluster: &Value) -> bool {
    let why = cluster.get("uncaptured").and_then(Value::as_str);
    let shows_a_screen = listed(cluster, "files")
        .iter()
        .filter_map(Value::as_str)
        .any(screen);
    shows_a_screen && listed(cluster, "captures").is_empty() && why.unwrap_or("").trim().is_empty()
}

fn missing(args: &str) -> Option<String> {
    let input = json::parse(args).ok()?;
    let names: Vec<&str> = listed(&input, "clusters")
        .iter()
        .filter(|cluster| lacking(cluster))
        .filter_map(|cluster| cluster.get("name").and_then(Value::as_str))
        .collect();
    (!names.is_empty()).then(|| names.join(", "))
}

fn reminder(clusters: &str) -> String {
    format!(
        "The review map shows no capture of the interface changed in: {clusters}. Whoever reviews a screen needs to see it. Take a screenshot with the browser tools, or record it with what the project has when the change is motion or a sequence of steps, and call ReviewMap again with it in captures. When you cannot capture it, call ReviewMap again with the reason in that cluster's uncaptured. Never invent a capture."
    )
}

impl Evidence {
    fn after(&self, session: &str, past: &Past) -> HookResult {
        if past.tool != "ReviewMap" || !past.ok {
            return HookResult::default();
        }
        let mut owed = self.owed.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(clusters) = missing(&past.args) else {
            owed.remove(session);
            return HookResult::default();
        };
        let told = HookResult::context(reminder(&clusters));
        owed.insert(session.to_string(), clusters);
        told
    }

    fn stopping(&self, session: &str) -> HookResult {
        let mut owed = self.owed.lock().unwrap_or_else(PoisonError::into_inner);
        match owed.remove(session) {
            Some(clusters) => HookResult::block(reminder(&clusters)),
            None => HookResult::default(),
        }
    }
}

impl Hook for Evidence {
    fn name(&self) -> &str {
        "evidence"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        Ok(match event {
            Event::PostToolUse { past, .. } => self.after(ctx.session, past),
            Event::Stop { .. } => self.stopping(ctx.session),
            _ => HookResult::default(),
        })
    }
}

#[cfg(test)]
mod tests;
