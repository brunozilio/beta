use super::mirrors::Order;
use super::{Queued, Screen, lock};
use commands::Aside;
use remote::audit::By;
use sdk::front::Request;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use ui::terminal::Event;
use words::tr;

use super::console::POLL;

impl<W: Write + Send + 'static> Screen<W> {
    pub fn follow(&self, mode: Arc<AtomicUsize>) {
        let _ = self.mode.set(mode);
    }

    pub fn remember_in(&self, always: builtin::modes::Always, home: &str) {
        let _ = self.always.set((always, home.to_string()));
    }

    pub(super) fn remember(&self, request: &Request) -> Result<(), String> {
        let Some((always, home)) = self.always.get() else {
            return Ok(());
        };
        match request.from {
            Some(task) => {
                let path = builtin::modes::relayed_path(home, task);
                builtin::modes::remember_relayed(&local::files::Files, &path, request.tool)
            }
            None => {
                always.remember(request.tool);
                Ok(())
            }
        }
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
        Ok(taken.into_iter().map(|(_, text, _)| text).collect())
    }

    pub fn ordered(&self) -> Result<bool, String> {
        let orders = std::mem::take(&mut *lock(&self.mirrors.orders));
        let mut cancelled = false;
        for order in orders {
            match order {
                Order::Cancel => cancelled = true,
                Order::Mode(name) => self.switch_to(&name)?,
            }
        }
        Ok(cancelled)
    }

    pub fn ears(&self) -> crate::voice::live::Heard {
        let mirrors = Arc::clone(&self.mirrors);
        Arc::new(move |text| lock(&mirrors.said).push((text, By::owner("terminal"))))
    }

    fn hear(&self) -> Result<(), String> {
        let said = std::mem::take(&mut *lock(&self.mirrors.said));
        if said.is_empty() {
            return Ok(());
        }
        let shown = {
            let mut queue = lock(&self.queue);
            queue.extend(said.into_iter().map(|(text, by)| (None, text, by)));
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
        let (who, text, by) = next;
        self.by(by);
        Ok(Some((who, text)))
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
            let pumping = scope.spawn(|| {
                let _cancelling = CancelOnPanic(&self.cancel);
                self.pump(&done, main, aside)
            });
            work();
            done.store(true, Ordering::SeqCst);
            let stopped =
                || Err(tr!("The keyboard reader stopped, so the turn was cancelled").to_string());
            pumping.join().unwrap_or_else(|_| stopped())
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
            if self.remote.headless() && self.remote.ended() {
                self.cancel(true);
            }
            if self.ordered()? {
                self.cancel(true);
            }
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
            self.glanced(who, &text);
            return Ok(());
        }
        let shown = {
            let mut queue = lock(&self.queue);
            queue.push_back((who, text, self.person(who)));
            texts(&queue)
        };
        self.queue_shown(shown)
    }
}

struct CancelOnPanic<'a>(&'a AtomicBool);

impl Drop for CancelOnPanic<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.store(true, Ordering::SeqCst);
        }
    }
}

fn texts(queue: &VecDeque<Queued>) -> Vec<String> {
    queue.iter().map(|(_, text, _)| text.clone()).collect()
}

#[cfg(test)]
mod tests;
