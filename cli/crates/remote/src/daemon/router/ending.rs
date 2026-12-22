use super::Router;
use super::state::{closed, error, send};
use crate::daemon::team::Team;
use crate::value::{object, string};

impl Router {
    pub fn shared_by(self, team: Team) -> Router {
        self.state().team = team;
        self
    }

    pub(in crate::daemon) fn failed(&self, ticket: &str, problem: &str) {
        let mut state = self.state();
        let waiting = state.tickets.remove(ticket);
        if let Some(entry) = waiting.and_then(|phone| state.phones.get(&phone)) {
            send(&entry.outbox, &error(problem));
        }
    }

    pub fn working(&self) -> usize {
        let state = self.state();
        let ours = state.agents.iter().filter(|each| each.origin == "phone");
        ours.filter(|each| each.shown != "idle").count()
    }

    pub fn end_all(&self) {
        let state = self.state();
        let end = object(vec![("type", string("end"))]);
        for agent in &state.agents {
            send(&agent.outbox, &end);
        }
        for viewer in state.phones.values() {
            if let Some(session) = &viewer.open {
                send(&viewer.outbox, &closed(session));
            }
        }
    }
}
