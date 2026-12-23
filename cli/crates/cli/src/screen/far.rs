use super::mirrors::Mirrors;
use super::{Screen, Ui, lock};
use remote::audit::By;
use remote::{Answer, Asked, Link, Seat};
use sdk::ports::{Chunks, Head};
use std::io::Write;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SILENT: Duration = Duration::from_secs(600);
const LOOK: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Can {
    Compute,
    Browse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    Phone(u64),
    Own,
    Nobody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unanswered {
    Cancelled,
    Stopped,
}

type Known = Box<dyn Fn(u64) -> Option<By> + Send + Sync>;

pub struct Far<W: Write> {
    remote: Link,
    mirrors: Arc<Mirrors<W>>,
    commanding: Arc<Mutex<Option<u64>>>,
    ui: Ui<W>,
    person: Known,
    last: Mutex<Option<(u64, String)>>,
}

fn head(status: u16) -> Head {
    let kind = match status {
        200 => "text/event-stream",
        _ => "application/json",
    };
    Head {
        status,
        headers: vec![("content-type".to_string(), kind.to_string())],
    }
}

fn able(seat: &Seat, can: Can) -> bool {
    match can {
        Can::Compute => seat.computes,
        Can::Browse => seat.browses,
    }
}

pub(super) fn exchange<W: Write + Send + 'static>(
    (remote, mirrors): (&Link, &Mirrors<W>),
    phone: u64,
    (method, path, body): (&str, &str, &str),
    chunks: Chunks,
    cancelled: &dyn Fn() -> bool,
) -> Result<Head, Unanswered> {
    let (id, answers) = mirrors.asks.open(phone);
    remote.ask_to(
        phone,
        &Asked {
            id,
            method: method.to_string(),
            path: path.to_string(),
            body: body.to_string(),
        },
    );
    let gone = || mirrors.find(phone).is_none();
    let answered = answered(&answers, chunks, (&gone, cancelled));
    let whole = matches!(answered, Ok((_, true)));
    if !whole {
        remote.unask_to(phone, id);
    }
    mirrors.asks.close(id);
    answered.map(|(head, _)| head)
}

fn answered(
    answers: &Receiver<Answer>,
    chunks: Chunks,
    (gone, cancelled): (&dyn Fn() -> bool, &dyn Fn() -> bool),
) -> Result<(Head, bool), Unanswered> {
    let (mut first, mut heard) = (None, Instant::now());
    loop {
        if cancelled() {
            return Err(Unanswered::Cancelled);
        }
        match answers.recv_timeout(LOOK) {
            Ok(answer) => {
                heard = Instant::now();
                let head = first.get_or_insert_with(|| head(answer.status));
                let data = answer.data.as_bytes();
                if !data.is_empty() && !chunks(head, data) {
                    return Ok((head.clone(), false));
                }
                if answer.done {
                    return Ok((head.clone(), true));
                }
            }
            Err(RecvTimeoutError::Timeout) if !gone() && heard.elapsed() < SILENT => {}
            Err(_) => return Err(Unanswered::Stopped),
        }
    }
}

impl<W: Write + Send + 'static> Far<W> {
    fn seated(&self, phone: u64, can: Can) -> bool {
        let seat = self.mirrors.find(phone).and_then(|each| each.seat);
        seat.is_some_and(|seat| able(&seat, can))
    }

    fn returned(&self, commander: u64, can: Can) -> Option<u64> {
        let last = lock(&self.last).clone()?;
        let (known, person) = last;
        if known != commander || self.mirrors.find(commander).is_some() {
            return None;
        }
        let mut same = self.mirrors.ready().into_iter().map(|each| each.phone);
        same.find(|phone| {
            let by = (self.person)(*phone);
            by.is_some_and(|by| by.who.id == person) && self.seated(*phone, can)
        })
    }

    pub fn whose(&self, can: Can) -> Whose {
        let Some(commander) = *lock(&self.commanding) else {
            return match lock(&self.ui).interactive() {
                true => Whose::Own,
                false => Whose::Nobody,
            };
        };
        let found = match self.seated(commander, can) {
            true => Some(commander),
            false => self.returned(commander, can),
        };
        let Some(phone) = found else {
            return Whose::Nobody;
        };
        if let Some(by) = (self.person)(phone) {
            *lock(&self.last) = Some((commander, by.who.id));
        }
        Whose::Phone(phone)
    }

    pub fn ask(
        &self,
        phone: u64,
        (path, body): (&str, &str),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(u16, String), Unanswered> {
        let mut told = Vec::new();
        let head = exchange(
            (&self.remote, &self.mirrors),
            phone,
            ("POST", path, body),
            &mut |_, data| {
                told.extend_from_slice(data);
                true
            },
            cancelled,
        )?;
        Ok((head.status, String::from_utf8_lossy(&told).into_owned()))
    }
}

impl<W: Write + Send + 'static> Screen<W> {
    pub fn far(&self) -> Far<W> {
        let remote = self.remote.clone();
        let known = self.remote.clone();
        Far {
            remote,
            mirrors: Arc::clone(&self.mirrors),
            commanding: Arc::clone(&self.commanding),
            ui: Arc::clone(&self.ui),
            person: Box::new(move |phone| known.person(phone)),
            last: Mutex::default(),
        }
    }
}

#[cfg(test)]
mod tests;
