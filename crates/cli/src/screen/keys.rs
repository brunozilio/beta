use super::{Screen, lock};
use commands::Aside;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use sys::tr;
use ui::terminal::Event;

use super::console::POLL;

impl<W: Write + Send + 'static> Screen<W> {
    pub fn follow(&self, mode: Arc<AtomicUsize>) {
        let _ = self.mode.set(mode);
    }

    pub fn cycle(&self, chosen: usize) {
        if let Some(mode) = self.mode.get() {
            mode.store(chosen, Ordering::SeqCst);
        }
    }

    fn move_away(&self) -> Result<(), String> {
        if self.moving.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        self.cancel(true);
        self.flash(tr!(
            "Moving this session to the background once its current step ends"
        ))
    }

    pub fn take_moving(&self) -> bool {
        self.moving.swap(false, Ordering::SeqCst)
    }

    pub fn take_queue(&self) -> Result<Vec<String>, String> {
        self.hear()?;
        let taken = std::mem::take(&mut *lock(&self.queue));
        self.queue_shown(Vec::new())?;
        Ok(taken.into_iter().map(|(_, text)| text).collect())
    }

    fn hear(&self) -> Result<(), String> {
        let said = std::mem::take(&mut *lock(&self.mirrors.said));
        if said.is_empty() {
            return Ok(());
        }
        let shown = {
            let mut queue = lock(&self.queue);
            queue.extend(said.into_iter().map(|text| (None, text)));
            texts(&queue)
        };
        self.queue_shown(shown)
    }

    pub fn queued(&self) -> Result<Option<(Option<u64>, String)>, String> {
        self.hear()?;
        let (next, rest) = {
            let mut queue = lock(&self.queue);
            let Some(next) = queue.pop_front() else {
                return Ok(None);
            };
            (next, texts(&queue))
        };
        self.queue_shown(rest)?;
        Ok(Some(next))
    }

    pub(super) fn pumped(
        &self,
        work: &mut dyn FnMut(),
        aside: Option<&Aside>,
    ) -> Result<(), String> {
        let main = lock(&self.ui).interactive();
        self.cancel(false);
        let done = AtomicBool::new(false);
        if !main && !self.remote.linked() {
            work();
            return Ok(());
        }
        thread::scope(|scope| {
            let pumping = scope.spawn(|| self.pump(&done, main, aside));
            work();
            done.store(true, Ordering::SeqCst);
            pumping.join().unwrap_or(Ok(()))
        })
    }

    pub(super) fn pump(
        &self,
        done: &AtomicBool,
        main: bool,
        aside: Option<&Aside>,
    ) -> Result<(), String> {
        while !done.load(Ordering::SeqCst) {
            self.hear()?;
            let polled = self.poll(main).inspect_err(|_| self.cancel(true))?;
            let Some((who, event)) = polled else {
                thread::sleep(POLL);
                continue;
            };
            match event {
                Event::Line(text) => self.typed(who, text, aside)?,
                Event::Unqueue => {
                    let shown = {
                        let mut queue = lock(&self.queue);
                        queue.pop_back();
                        texts(&queue)
                    };
                    self.queue_shown(shown)?;
                }
                Event::Interrupt => self.cancel(true),
                Event::CycleMode(chosen) => self.moved(chosen)?,
                Event::Sessions => match who {
                    Some(phone) => self.remote.back(phone),
                    None => self.move_away()?,
                },
                Event::Eof | Event::Rewind | Event::Ask(_) | Event::Draft(_) | Event::Tick => {}
            }
        }
        Ok(())
    }

    fn typed(&self, who: Option<u64>, text: String, aside: Option<&Aside>) -> Result<(), String> {
        let beside = aside.and_then(|aside| aside(self, &text));
        if let Some((tabs, opened)) = beside
            && lock(&self.view(who)).glance(tabs, opened)?
        {
            return Ok(());
        }
        let shown = {
            let mut queue = lock(&self.queue);
            queue.push_back((who, text));
            texts(&queue)
        };
        self.queue_shown(shown)
    }
}

fn texts(queue: &VecDeque<(Option<u64>, String)>) -> Vec<String> {
    queue.iter().map(|(_, text)| text.clone()).collect()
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

    fn usage(_: &dyn commands::Console, line: &str) -> Option<(Vec<commands::Tab>, usize)> {
        let tab = ("Usage".to_string(), vec!["12% used".to_string()]);
        (line == "/usage").then(|| (vec![tab], 0))
    }

    #[test]
    fn a_status_panel_typed_during_a_turn_opens_at_once_while_other_lines_wait() {
        let screen = Screen::new(Arc::new(Mutex::new(Terminal::new(
            Vec::new(),
            Vec::new(),
            true,
        ))));
        assert_eq!(
            screen.typed(None, "/usage".to_string(), Some(&usage)),
            Ok(())
        );
        assert_eq!(
            screen.typed(None, "later".to_string(), Some(&usage)),
            Ok(())
        );
        assert_eq!(screen.queued(), Ok(Some((None, "later".to_string()))));
        assert_eq!(screen.queued(), Ok(None));
    }

    #[test]
    fn a_status_panel_waits_in_the_queue_where_no_panel_can_open() {
        let screen = screen();
        assert_eq!(
            screen.typed(None, "/usage".to_string(), Some(&usage)),
            Ok(())
        );
        assert_eq!(screen.queued(), Ok(Some((None, "/usage".to_string()))));
    }

    #[test]
    fn lines_typed_during_a_turn_come_back_in_order() {
        let screen = screen();
        lock(&screen.queue).extend([(None, "first".to_string()), (Some(7), "second".to_string())]);
        assert_eq!(screen.queued(), Ok(Some((None, "first".to_string()))));
        assert_eq!(screen.queued(), Ok(Some((Some(7), "second".to_string()))));
        assert_eq!(screen.queued(), Ok(None));
    }

    #[test]
    fn left_during_a_turn_stops_it_once_to_move_it_and_hands_over_the_typed_lines() {
        let screen = screen();
        assert!(!screen.take_moving());
        assert_eq!(screen.move_away(), Ok(()));
        assert_eq!(screen.move_away(), Ok(()));
        assert!(screen.cancel.load(Ordering::SeqCst));
        lock(&screen.queue).extend([(None, "also check the docs".to_string())]);
        assert!(screen.take_moving());
        assert!(!screen.take_moving());
        assert_eq!(
            screen.take_queue(),
            Ok(vec!["also check the docs".to_string()])
        );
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
