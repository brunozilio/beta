use super::{Screen, lock};
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use ui::terminal::Event;

use super::console::POLL;

impl<W: Write> Screen<W> {
    pub fn follow(&self, mode: Arc<AtomicUsize>) {
        let _ = self.mode.set(mode);
    }

    pub fn cycle(&self, chosen: usize) {
        if let Some(mode) = self.mode.get() {
            mode.store(chosen, Ordering::SeqCst);
        }
    }

    pub fn queued(&self) -> Result<Option<String>, String> {
        let mut queue = lock(&self.queue);
        let Some(next) = queue.pop_front() else {
            return Ok(None);
        };
        lock(&self.ui).set_queued(queue.iter().cloned().collect())?;
        Ok(Some(next))
    }

    pub(super) fn pump(&self, done: &AtomicBool) -> Result<(), String> {
        while !done.load(Ordering::SeqCst) {
            let event = lock(&self.ui).poll_event();
            let event = event.inspect_err(|_| self.cancel(true))?;
            match event {
                Event::Line(text) => {
                    let mut queue = lock(&self.queue);
                    queue.push_back(text);
                    lock(&self.ui).set_queued(queue.iter().cloned().collect())?;
                }
                Event::Unqueue => {
                    lock(&self.queue).pop_back();
                }
                Event::Interrupt => self.cancel(true),
                Event::CycleMode(chosen) => self.cycle(chosen),
                Event::Eof | Event::Rewind | Event::Tick => thread::sleep(POLL),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use ui::terminal::Terminal;

    fn screen() -> Screen<Vec<u8>> {
        Screen::new(Arc::new(Mutex::new(Terminal::new(
            Vec::new(),
            Vec::new(),
            false,
        ))))
    }

    #[test]
    fn lines_typed_during_a_turn_come_back_in_order() {
        let screen = screen();
        lock(&screen.queue).extend(["first".to_string(), "second".to_string()]);
        assert_eq!(screen.queued(), Ok(Some("first".to_string())));
        assert_eq!(screen.queued(), Ok(Some("second".to_string())));
        assert_eq!(screen.queued(), Ok(None));
    }

    #[test]
    fn the_mode_key_moves_the_mode_the_screen_follows_and_nothing_before() {
        let screen = screen();
        screen.cycle(2);
        let mode = Arc::new(AtomicUsize::new(0));
        screen.follow(Arc::clone(&mode));
        screen.cycle(1);
        assert_eq!(mode.load(Ordering::SeqCst), 1);
    }
}
