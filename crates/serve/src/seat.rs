use crate::front;
use harness::Session;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use wire::peer::{Answer, Fault};

pub(crate) struct Seat<'s, 'a> {
    pub(crate) session: &'s mut Session<'a>,
    pub(crate) front: &'s front::Remote,
}

pub(crate) type Job = Box<dyn FnOnce(&mut Seat) -> Answer + Send>;

pub(crate) type Jobs = Receiver<(Option<Job>, Sender<Answer>)>;

pub(crate) fn serve(
    session: &mut Session,
    front: &front::Remote,
    (jobs, closing): (&Jobs, &AtomicBool),
) -> Option<Sender<Answer>> {
    for (job, reply) in jobs {
        let Some(job) = job else {
            return Some(reply);
        };
        if closing.load(Ordering::SeqCst) {
            let _ = reply.send(Err(gone()));
            continue;
        }
        let mut seat = Seat {
            session: &mut *session,
            front,
        };
        let _ = reply.send(job(&mut seat));
    }
    None
}

pub(crate) fn gone() -> Fault {
    Fault::from("the session is closed; open it again with session.open")
}
