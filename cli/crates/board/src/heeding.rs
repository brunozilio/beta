use crate::agents::CARRIED;
use crate::asks::{allowance, allowed_already};
use crate::events::PAGES;
use crate::flow::Flow;
use crate::outline::planned;
use crate::probing::STUCK;
use crate::resuming::{building, rested};
use crate::runner::{Ended, Heed, commanded};
use crate::titles;
use crate::value::{list, set, text, whole};
use json::Value;

impl Heed for Flow {
    fn asked(&self, id: &str, ask: &Value) -> bool {
        let Ok(card) = self.card(id) else {
            return false;
        };
        let Some(asked) = whole(ask, "asked") else {
            return false;
        };
        if allowed_already(&card, ask) {
            self.runner.answer(id, asked, allowance(true));
            self.did(id, "approve", &[("tool", text(ask, "tool"))]);
            let said = "Allowed: all edits are allowed this session";
            let item = text(ask, "id");
            self.store
                .edit(id, |card| card.mark(item, "answered", Some(said)));
            return true;
        }
        if self.trusted(&card, (asked, ask)) {
            return true;
        }
        let pages = list(ask, "pages");
        if text(ask, "ask") == "review" && !pages.is_empty() {
            let texts: Vec<&str> = pages.iter().map(|page| text(page, "text")).collect();
            let plan = texts.join(PAGES).trim().to_string();
            let mut shown = planned(&plan);
            if pages.len() > 1
                || pages
                    .iter()
                    .any(|page| !matches!(text(page, "name"), "" | "Plan"))
            {
                set(&mut shown, "fixed", Value::Bool(true));
            }
            self.store.edit(id, |card| {
                card.say("plan", &plan);
                card.say("planState", "pending");
                if !building(card) {
                    card.say("column", "planning");
                }
                card.set(STUCK, Value::Null);
                titles::planned(card, shown);
            });
            self.understood(id);
            self.doubted(&card);
        }
        false
    }

    fn turned(&self, id: &str, ended: &Ended) {
        if let Err(why) = self.finished(id, ended) {
            self.fail(id, &why);
        }
        if ended.ok && !commanded(&ended.line) && ended.line != CARRIED {
            self.understood(id);
        }
        self.tried(id, &ended.line);
        if self.store.edit(id, rested) == Some(true) {
            self.store.changed((id, false), |_| ());
        }
    }
}
