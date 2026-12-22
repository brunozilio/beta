use crate::accounts::variable;
use crate::card::Card;
use crate::flow::Flow;
use crate::value::{object, string, text};
use json::Value;
use std::thread;
use std::time::Duration;

pub const STUCK: &str = "stuck";
const VERB: &str = "probe";
const LONGEST: Duration = Duration::from_secs(60);
const KINDS: [&str; 2] = ["write", "run"];
const WORK: [&str; 5] = ["Write", "Edit", "NotebookEdit", "Bash", "REPL"];
const SILENT: &str = "the check of the task's folder gave no answer; try again";

pub(crate) fn refused(card: &Card) -> bool {
    let turn = card.items().iter().rev();
    let mut turn = turn.take_while(|item| text(item, "kind") != "plan");
    turn.any(|item| {
        text(item, "kind") == "tool"
            && text(item, "status") == "failed"
            && WORK.contains(&text(item, "name"))
    })
}

fn stuck(found: &Value) -> Value {
    let kept = KINDS.map(|kind| (kind, text(found, kind)));
    let kept = kept.into_iter().filter(|(_, why)| !why.is_empty());
    let kept: Vec<(&str, Value)> = kept.map(|(kind, why)| (kind, string(why))).collect();
    match kept.is_empty() {
        true => Value::Null,
        false => object(kept),
    }
}

fn waiting(card: &Card) -> Option<String> {
    let mut plans = card.items().iter().rev();
    let plan = plans.find(|item| text(item, "kind") == "plan")?;
    card.is("planState", "pending")
        .then(|| text(plan, "id").to_string())
}

impl Flow {
    fn probe(&self, card: &Card, longest: Duration) -> Result<Value, String> {
        let program = self.runner.program().to_string_lossy();
        let mut command = self.programs.command(&program);
        command
            .args([VERB, "--trust-workspace"])
            .current_dir(card.text("worktree"));
        let lent = self.lent_for(card.id())?;
        command.envs(lent.map(|lent| (variable(), lent)));
        let found = self.once((command, String::new()), (VERB, longest))?;
        found.map(|found| stuck(&found)).ok_or(SILENT.to_string())
    }

    pub(crate) fn probed(&self, id: &str, longest: Duration) -> Result<(), String> {
        let card = self.card(id)?;
        let plan = waiting(&card).ok_or("there is no plan waiting for approval")?;
        let found = self.probe(&card, longest)?;
        self.store.changed((id, false), |card| {
            let same = waiting(card).as_ref() == Some(&plan);
            let new = same && card.0.get(STUCK).unwrap_or(&Value::Null) != &found;
            if new {
                card.set(STUCK, found);
            }
            new
        });
        Ok(())
    }

    pub(crate) fn checked(&self, id: &str) -> Result<(), String> {
        self.probed(id, LONGEST)
    }

    pub(crate) fn doubted(&self, card: &Card) {
        if refused(card) {
            let (flow, id) = (self.clone(), card.id().to_string());
            let errand = self.errands.begin(&id);
            thread::spawn(move || {
                let _ = flow.checked(&id);
                drop(errand);
            });
        }
    }
}

#[cfg(test)]
mod tests;
