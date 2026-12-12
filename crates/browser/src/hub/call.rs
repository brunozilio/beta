use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use json::Value;

use super::{DISCONNECTED, Hub, Pending};
use crate::value::{number, set};

impl Hub {
    pub fn answer(&self, device: &str, id: u64, result: Result<Value, String>) {
        let mut state = self.state();
        let Some(asked) = state.pending.get(&id).map(|pending| pending.connection) else {
            return;
        };
        let same = state
            .browsers
            .iter()
            .any(|linked| linked.connection == asked && linked.info.device_id == device);
        if !same {
            return;
        }
        if let Some(pending) = state.pending.remove(&id) {
            let _ = pending.reply.send(result);
        }
    }

    pub fn call(&self, device: &str, message: Value, wait: Duration) -> Result<Value, String> {
        let (id, receiver) = self.send(device, message)?;
        let answer = receiver.recv_timeout(wait);
        self.state().pending.remove(&id);
        match answer {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(format!(
                "The browser did not answer within {} seconds. The page may be stuck or showing a dialog; take a screenshot to check.",
                wait.as_secs()
            )),
            Err(RecvTimeoutError::Disconnected) => Err(DISCONNECTED.to_string()),
        }
    }

    fn send(
        &self,
        device: &str,
        mut message: Value,
    ) -> Result<(u64, Receiver<Result<Value, String>>), String> {
        let mut state = self.state();
        let Some(linked) = state
            .browsers
            .iter()
            .find(|linked| linked.info.device_id == device)
        else {
            return Err(DISCONNECTED.to_string());
        };
        let (connection, outbox) = (linked.connection, linked.outbox.clone());
        state.next += 1;
        let id = state.next;
        let (reply, receiver) = channel();
        state.pending.insert(id, Pending { connection, reply });
        drop(state);
        set(&mut message, "id", number(id as f64));
        if outbox.send(message.to_json()).is_err() {
            self.state().pending.remove(&id);
            return Err(DISCONNECTED.to_string());
        }
        Ok((id, receiver))
    }
}

#[cfg(test)]
mod tests;
