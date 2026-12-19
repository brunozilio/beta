use std::thread;
use std::time::{Duration, Instant};

use super::Link;
use super::client::Joining;

const PAUSE: Duration = Duration::from_millis(250);
const REVIVE_AFTER: Duration = Duration::from_secs(3);
const GIVE_UP: Duration = Duration::from_secs(60);

impl Link {
    pub(super) fn lost(&self, generation: u64) {
        if self.state().generation != generation {
            return;
        }
        self.dropped();
        let waiting = self.state().generation;
        let start = Instant::now();
        let mut revived = false;
        while start.elapsed() < GIVE_UP {
            let (joined, session, status, reviver) = {
                let state = self.state();
                let over = state.generation != waiting || state.ended || state.replaced;
                let Some(joined) = state.joined.clone().filter(|_| !over) else {
                    return;
                };
                let reviver = state.reviver.clone();
                let (session, status) = (state.session.clone(), state.status.clone());
                (joined, session, status, reviver)
            };
            let joining = Joining {
                home: &joined.home,
                session: &session,
                origin: joined.origin,
                ticket: None,
            };
            if self.rejoin(&joining, status, waiting).is_ok() {
                return;
            }
            if start.elapsed() >= REVIVE_AFTER && !revived {
                revived = reviver.is_none_or(|revive| revive().is_ok());
            }
            thread::sleep(PAUSE);
        }
    }
}
