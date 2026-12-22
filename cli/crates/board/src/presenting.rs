use crate::card::Card;
use crate::events::PLANS;
use crate::flow::Flow;
use crate::outline::planned;
use crate::probing::STUCK;
use crate::runner::Ended;
use crate::titles;
use json::Value;
use std::fs;
use std::path::Path;

fn drafted(card: &Card, path: Option<&str>) -> String {
    let root = Path::new(card.text("worktree"));
    let (Some(path), true) = (path, root.is_absolute()) else {
        return String::new();
    };
    let plans = fs::canonicalize(root.join(PLANS));
    let file = fs::canonicalize(root.join(path));
    match (plans, file) {
        (Ok(plans), Ok(file)) if file.starts_with(&plans) && file.is_file() => {
            fs::read_to_string(file).unwrap_or_default()
        }
        _ => String::new(),
    }
}

impl Flow {
    pub(crate) fn planned(&self, card: &Card, ended: &Ended) {
        let plan = match ended.folded.plan.as_deref() {
            Some(plan) if !plan.is_empty() => plan.to_string(),
            _ => drafted(card, ended.folded.plan_path.as_deref()),
        };
        let plan = plan.trim();
        if plan.is_empty() || card.is("plan", plan) {
            return;
        }
        self.store.change(card.id(), |card| {
            card.say("plan", plan);
            card.say("planState", "pending");
            card.say("state", "waiting");
            card.set(STUCK, Value::Null);
            titles::planned(card, planned(plan));
        });
        self.doubted(card);
    }
}

#[cfg(test)]
mod tests;
