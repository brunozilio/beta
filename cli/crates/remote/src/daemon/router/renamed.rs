use json::Value;

use super::Router;
use super::ended::{self, Ended};
use super::state::send;
use crate::link::CLOSE;
use crate::value::{object, string, text};

const LONGEST: usize = 200;

impl Router {
    pub(in crate::daemon) fn renamed(&self, serial: u64, message: &Value) {
        let id = text(message, "id").trim();
        let mut state = self.state();
        let Some(at) = state.agents.iter().position(|each| each.serial == serial) else {
            return;
        };
        let old = state.agents[at].id.clone();
        if id.is_empty() || id.len() > LONGEST || id == old {
            return;
        }
        let home = state.home.clone();
        if let Some(left) = Ended::of(&state.agents[at]) {
            ended::add(&home, &mut state.ended, left);
        }
        ended::remove(&home, &mut state.ended, id);
        if let Some(person) = state.owners.of(&old).map(str::to_string) {
            state.owners.set(&home, id, &person);
        }
        state.release(&old);
        let taken = |each: &super::Agent| each.id == id && each.serial != serial;
        for other in state.agents.iter().filter(|each| taken(each)) {
            let replaced = object(vec![("type", string("replaced"))]);
            send(&other.outbox, &replaced);
            let _ = other.outbox.send(CLOSE.to_string());
        }
        state.agents.retain(|each| !taken(each));
        for agent in state.agents.iter_mut().filter(|each| each.serial == serial) {
            agent.id = id.to_string();
            agent.title = text(message, "title").to_string();
            agent.said = text(message, "said").to_string();
            agent.outcome = text(message, "outcome").to_string();
        }
        let moved = object(vec![
            ("type", string("moved")),
            ("session", string(old.as_str())),
            ("to", string(id)),
        ]);
        for viewer in state.phones.values_mut() {
            if viewer.open.as_deref() == Some(old.as_str()) {
                viewer.open = Some(id.to_string());
                send(&viewer.outbox, &moved);
            }
        }
        state.announce();
    }
}
