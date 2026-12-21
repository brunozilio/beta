use super::lock;
use remote::Answer;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Default)]
pub struct Asks {
    next: Mutex<u64>,
    open: Mutex<HashMap<u64, (u64, Sender<Answer>)>>,
}

impl Asks {
    pub fn open(&self, phone: u64) -> (u64, Receiver<Answer>) {
        let id = {
            let mut next = lock(&self.next);
            *next += 1;
            *next
        };
        let (to, from) = mpsc::channel();
        lock(&self.open).insert(id, (phone, to));
        (id, from)
    }

    pub fn heard(&self, phone: u64, answer: Answer) {
        let open = lock(&self.open);
        let Some((asked, to)) = open.get(&answer.id) else {
            return;
        };
        if *asked == phone {
            let _ = to.send(answer);
        }
    }

    pub fn close(&self, id: u64) {
        lock(&self.open).remove(&id);
    }
}

#[cfg(test)]
mod tests;
