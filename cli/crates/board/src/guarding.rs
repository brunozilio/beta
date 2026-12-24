use crate::board::Board;
use crate::card::Card;
use crate::due::{self, owed};
use crate::events::expire;
use crate::fixing::{dropped, settling};
use crate::jobs::lost;
use crate::machine::now;
use crate::rework;
use crate::routes::{Call, Refused, refuse};
use crate::runner::Runner;
use crate::starting::begun;
use crate::value::holds;
use std::path::Path;
use std::thread;
use std::time::Duration;

pub(crate) const WORKING: &str =
    "the agent is still working; wait for it to finish or stop it first";
const WAITING: &str = "the agent is waiting for an answer; answer it or stop it first";
const ENDING: u64 = 5_000;

pub(crate) fn busy(card: &Card) -> Option<&'static str> {
    match card.text("state") {
        "running" => Some(WORKING),
        "waiting" => Some(WAITING),
        _ => (settling(card) || owed(card)).then_some(WORKING),
    }
}

pub(crate) fn free(card: &Card) -> Result<(), Refused> {
    busy(card).map_or(Ok(()), |why| Err(refuse(409, why)))
}

impl Runner {
    fn exited(&self, pid: u32) -> bool {
        let asked = ["kill", "-0", &pid.to_string()];
        !self.programs.run(&asked, Path::new("/")).ok
    }

    pub(crate) fn halt(&self, id: &str) {
        let ended = self.live().remove(id);
        if let Some(pid) = ended.map(|live| live.pid) {
            self.signal(pid);
            let start = now();
            while !self.exited(pid) {
                if now().saturating_sub(start) > ENDING {
                    let line = ["kill", "-KILL", &pid.to_string()];
                    self.programs.run(&line, Path::new("/"));
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
        self.agents.lost(id);
        let cut = self.store.change(id, |card| {
            card.items_with(|items| expire(items));
            let planned = card.is("planState", "pending");
            let unfinished = matches!(card.text("state"), "running" | "waiting" | "failed");
            let cut = !planned && (unfinished || rework::was_stopped(card));
            dropped(card);
            due::dropped(card);
            begun(card);
            lost(card);
            card.say("state", if planned { "waiting" } else { "idle" });
            cut
        });
        if cut == Some(true) {
            rework::restores(&self.store, id);
        }
    }
}

impl Board {
    pub(crate) fn freed(&self, call: &Call) -> Result<(), Refused> {
        let card = self.flow.card(call.id)?;
        if !holds(call.body.get("stop")) {
            return free(&card);
        }
        if busy(&card).is_some() {
            self.flow.runner.halt(call.id);
            (self.noted)(call.person, "cancel", &[("task", call.id)]);
        }
        Ok(())
    }
}
