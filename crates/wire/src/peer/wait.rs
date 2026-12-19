use super::{Answer, held, request_of};
use super::{Fault, GiveUp, Incoming, Late, POLL, Peer, Pending, Serve, Waited, route};
use json::Value;
use std::sync::MutexGuard;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

impl Peer {
    pub fn ask_within(&self, method: &str, params: Value, limit: Duration) -> Answer {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (sink, mailbox) = mpsc::channel();
        held(&self.pending).waiting.insert(id, sink);
        let sent = self.send(&request_of(id, method, params, None));
        let answer = sent.and_then(|()| match mailbox.recv_timeout(limit) {
            Ok(Incoming::Answer(answer)) => answer,
            Ok(Incoming::Closed(reason)) => Err(Fault::from(reason)),
            Ok(Incoming::Asked { id, .. }) => {
                self.reply(
                    id,
                    Err(Fault::from("the program lends nothing to this call")),
                );
                Err(Fault::from(format!(
                    "{} asked for something while starting",
                    self.party.called
                )))
            }
            Err(_) => Err(Fault::from(format!(
                "{} did not answer {method} within {} seconds",
                self.party.called,
                limit.as_secs()
            ))),
        });
        held(&self.pending).waiting.remove(&id);
        answer
    }

    pub(super) fn abandon(
        &self,
        mut pending: MutexGuard<'_, Pending>,
        id: u64,
        mailbox: &Receiver<Incoming>,
        late: Option<Late>,
    ) {
        let mut answered_meanwhile = false;
        for incoming in mailbox.try_iter() {
            match incoming {
                Incoming::Answer(_) => answered_meanwhile = true,
                Incoming::Asked { id, .. } => self.reply(id, Err(Fault::from(route::NOT_WAITING))),
                Incoming::Closed(_) => {}
            }
        }
        let Some(late) = late else {
            return;
        };
        if answered_meanwhile {
            drop(pending);
            let _ = self.notify(&late.method, late.params);
        } else if pending.closed.is_none() {
            pending.abandoned.keep(id, late);
        }
    }

    pub(super) fn answer(
        &self,
        mailbox: &Receiver<Incoming>,
        serve: Serve,
        give_up: Option<GiveUp>,
    ) -> Waited {
        loop {
            let incoming = match self.next(mailbox, give_up) {
                Ok(incoming) => incoming,
                Err(reason) => return Waited::GaveUp(reason),
            };
            match incoming {
                Incoming::Answer(answer) => return Waited::Answered(answer),
                Incoming::Asked { id, method, params } => {
                    self.reply(id, serve(&method, &params));
                }
                Incoming::Closed(reason) => return Waited::Answered(Err(Fault::from(reason))),
            }
        }
    }

    fn next(
        &self,
        mailbox: &Receiver<Incoming>,
        give_up: Option<GiveUp>,
    ) -> Result<Incoming, String> {
        let Some(give_up) = give_up else {
            return Ok(mailbox
                .recv()
                .unwrap_or_else(|_| Incoming::Closed(self.stopped())));
        };
        loop {
            match mailbox.recv_timeout(POLL) {
                Ok(incoming) => return Ok(incoming),
                Err(RecvTimeoutError::Disconnected) => return Ok(Incoming::Closed(self.stopped())),
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(reason) = give_up() {
                        return Err(reason);
                    }
                }
            }
        }
    }
}
