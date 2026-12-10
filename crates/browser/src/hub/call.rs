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
mod tests {
    use crate::hub::tests::{info, sent};
    use crate::hub::{DISCONNECTED, Hub};
    use crate::value::{object, string, text, whole};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn a_call_gets_the_answer_with_its_id_and_fails_when_the_browser_leaves() {
        let hub = Hub::default();
        let (outbox, inbox) = channel();
        let connection = hub.link(info("a"), outbox);
        let answering = hub.clone();
        let worker = std::thread::spawn(move || {
            let first = sent(&inbox);
            let id = whole(&first, "id").unwrap();
            answering.answer("b", id, Ok(string("intruder")));
            answering.answer("a", id, Ok(string(text(&first, "tool"))));
            let second = sent(&inbox);
            assert!(whole(&second, "id").is_some());
            answering.unlink(connection);
        });
        let call = || object(vec![("type", string("call")), ("tool", string("find"))]);
        let wait = Duration::from_secs(5);
        assert_eq!(hub.call("a", call(), wait), Ok(string("find")));
        assert_eq!(hub.call("a", call(), wait), Err(DISCONNECTED.to_string()));
        worker.join().unwrap();
    }
}
