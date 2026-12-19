use super::RELEASE;
use crate::codec::Fields;
use crate::peer::Peer;
use std::sync::Weak;

pub struct Handle {
    pub id: u64,
    peer: Weak<Peer>,
}

impl Handle {
    pub fn new(id: u64, peer: Weak<Peer>) -> Handle {
        Handle { id, peer }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if let Some(peer) = self.peer.upgrade() {
            let _ = peer.notify(RELEASE, Fields::new().with("state", &self.id).done());
        }
    }
}
