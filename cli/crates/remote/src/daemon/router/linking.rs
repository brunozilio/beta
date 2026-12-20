use std::sync::mpsc::Sender;

use access::Principal;

use super::Router;
use super::state::{Phone, Sits, send};
use crate::link::CLOSE;

impl Router {
    pub fn phone_link(&self, outbox: Sender<String>, principal: Principal) -> u64 {
        self.link(outbox, principal, Sits::Phone)
    }

    pub fn seat_link(&self, outbox: Sender<String>, principal: Principal) -> u64 {
        self.link(outbox, principal, Sits::Afar)
    }

    pub fn viewer_link(&self, outbox: Sender<String>) -> u64 {
        self.link(outbox, Principal::owner(), Sits::Here)
    }

    fn link(&self, outbox: Sender<String>, principal: Principal, sits: Sits) -> u64 {
        let mut state = self.state();
        state.next += 1;
        let id = state.next;
        send(&outbox, &state.listing(&principal));
        let phone = Phone {
            outbox,
            open: None,
            holds: false,
            principal,
            sits,
        };
        state.phones.insert(id, phone);
        id
    }

    pub fn drop_phones(&self) {
        let mut state = self.state();
        let remote = state.phones.iter().filter(|(_, entry)| !entry.seated());
        let phones: Vec<u64> = remote.map(|(phone, _)| *phone).collect();
        for phone in phones.iter().copied() {
            state.leave(phone);
            if let Some(entry) = state.phones.remove(&phone) {
                let _ = entry.outbox.send(CLOSE.to_string());
            }
        }
        state.tickets.retain(|_, waiting| !phones.contains(waiting));
    }
}
