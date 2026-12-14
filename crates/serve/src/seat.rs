use crate::front;
use harness::Session;
use std::sync::mpsc::{Receiver, Sender};
use wire::peer::{Answer, Fault};

pub(crate) struct Seat<'s, 'a> {
    pub(crate) session: &'s mut Session<'a>,
    pub(crate) front: &'s front::Remote,
    pub(crate) closing: bool,
}

pub(crate) type Job = Box<dyn FnOnce(&mut Seat) -> Answer + Send>;

pub(crate) type Jobs = Receiver<(Job, Sender<Answer>)>;

pub(crate) fn serve(
    session: &mut Session,
    front: &front::Remote,
    jobs: &Jobs,
) -> Option<Sender<Answer>> {
    for (job, reply) in jobs {
        let mut seat = Seat {
            session: &mut *session,
            front,
            closing: false,
        };
        let answer = job(&mut seat);
        if seat.closing {
            return Some(reply);
        }
        let _ = reply.send(answer);
    }
    None
}

pub(crate) fn gone() -> Fault {
    Fault::from("the session is closed; open it again with session.open")
}
