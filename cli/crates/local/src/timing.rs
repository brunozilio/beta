use crate::started::Started;
use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub const BEGINS: u8 = 2;
pub const ENDS: u8 = 3;
const LONGEST: Duration = Duration::from_secs(30 * 60);

pub(crate) struct Timing {
    runs: Arc<AtomicBool>,
    most: Duration,
    ran: Duration,
    apart: Duration,
    at: Instant,
}

fn marked(mut marks: impl Read, runs: &AtomicBool) {
    let mut mark = [0_u8];
    while let Ok(1) = marks.read(&mut mark) {
        match mark {
            [BEGINS] => runs.store(true, Ordering::SeqCst),
            [ENDS] => runs.store(false, Ordering::SeqCst),
            _ => {}
        }
    }
}

impl Timing {
    pub(crate) fn of(child: &mut Started, timeout_ms: u64) -> Timing {
        let marks = child.stderr.take();
        let runs = Arc::new(AtomicBool::new(marks.is_none()));
        if let Some(marks) = marks {
            let runs = Arc::clone(&runs);
            thread::spawn(move || marked(marks, &runs));
        }
        Timing {
            runs,
            most: Duration::from_millis(timeout_ms),
            ran: Duration::ZERO,
            apart: Duration::ZERO,
            at: Instant::now(),
        }
    }

    pub(crate) fn over(&mut self) -> Option<u64> {
        let since = self.at.elapsed();
        self.at += since;
        let (spent, most) = match self.runs.load(Ordering::SeqCst) {
            true => (&mut self.ran, self.most),
            false => (&mut self.apart, LONGEST),
        };
        *spent += since;
        (*spent >= most).then_some(most.as_millis() as u64)
    }
}
