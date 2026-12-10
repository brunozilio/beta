use super::{Screen, Ui, lock};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const LATE: Duration = Duration::from_millis(150);
const TICK: Duration = Duration::from_millis(100);

impl<W: Write + Send + 'static> Screen<W> {
    pub(super) fn loaded_while(
        &self,
        title: &str,
        text: &str,
        work: &mut dyn FnMut(),
    ) -> Result<(), String> {
        let view = self.commanding();
        if !lock(&view).interactive() {
            work();
            return Ok(());
        }
        let done = AtomicBool::new(false);
        thread::scope(|scope| {
            let shown = scope.spawn(|| shown(&view, title, text, &done));
            work();
            done.store(true, Ordering::SeqCst);
            shown.join().unwrap_or(Ok(()))
        })
    }
}

fn shown<W: Write>(view: &Ui<W>, title: &str, text: &str, done: &AtomicBool) -> Result<(), String> {
    let started = Instant::now();
    while started.elapsed() < LATE {
        if done.load(Ordering::SeqCst) {
            return Ok(());
        }
        thread::sleep(TICK.min(LATE));
    }
    lock(view).loading(title, text)?;
    while !done.load(Ordering::SeqCst) {
        thread::sleep(TICK);
        lock(view).animate()?;
    }
    lock(view).loaded()
}
