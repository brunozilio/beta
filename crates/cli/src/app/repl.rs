use super::Repl;
use crate::screen::{POLL, lock};
use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};
use ui::terminal::Event;

const MAIL_EVERY: Duration = Duration::from_secs(1);
const NO_REWIND: &str = "There is nothing to rewind.";
const REWOUND: &str =
    "Rewound: your last message is back in the box. Files it changed stay as they are.";

impl<W: Write + Send> Repl<'_, W> {
    pub fn repl(&mut self) -> Result<(), String> {
        loop {
            let Some(text) = self.next_input()? else {
                return Ok(());
            };
            if let Err(message) = commands::handle(&mut self.app, text.trim()) {
                self.screen.remote.error(&message);
                lock(&self.ui).print(&format!("error: {message}"))?;
            }
            self.screen.remote.handled();
            self.app
                .remote
                .status(commands::views::remote::status(&self.app));
            if self.app.leaving {
                return Ok(());
            }
        }
    }

    fn next_input(&mut self) -> Result<Option<String>, String> {
        let Some(queued) = self.screen.queued()? else {
            return self.read();
        };
        if !commands::quiet(&queued) {
            lock(&self.ui).print(&format!("> {queued}"))?;
        }
        Ok(Some(queued))
    }

    fn read(&mut self) -> Result<Option<String>, String> {
        if self.screen.remote.headless() {
            return Ok(self.screen.remote.wait_message());
        }
        if !self.app.interactive {
            return lock(&self.ui).read_line();
        }
        self.list_files()?;
        lock(&self.ui).prompt(&self.hint())?;
        let mut checked = Some(Instant::now());
        loop {
            checked = self.mail(checked)?;
            if let Some(text) = self.screen.remote.take() {
                lock(&self.ui).echo(&text)?;
                return Ok(Some(text));
            }
            let event = lock(&self.ui).poll_event()?;
            match event {
                Event::Line(text) => {
                    if !commands::quiet(&text) {
                        lock(&self.ui).echo(&text)?;
                    }
                    return Ok(Some(text));
                }
                Event::Rewind => self.rewind()?,
                Event::Eof | Event::Interrupt => return Ok(None),
                Event::CycleMode(mode) => self.screen.cycle(mode),
                Event::Unqueue | Event::Tick => thread::sleep(POLL),
            }
        }
    }

    fn mail(&mut self, checked: Option<Instant>) -> Result<Option<Instant>, String> {
        let Some(when) = checked else {
            return Ok(None);
        };
        if when.elapsed() < MAIL_EVERY {
            return Ok(Some(when));
        }
        if self.app.session.relay_asks() > 0 {
            lock(&self.ui).prompt(&self.hint())?;
        }
        if !self.app.session.waiting() {
            return Ok(Some(Instant::now()));
        }
        let woken = self.app.wake();
        lock(&self.ui).prompt(&self.hint())?;
        match woken {
            Ok(()) => Ok(Some(Instant::now())),
            Err(message) => {
                lock(&self.ui).print(&format!("error: {message}"))?;
                Ok(None)
            }
        }
    }

    fn list_files(&self) -> Result<(), String> {
        match builtin::tools::workspace_files(self.app.host.files, &self.app.host.root) {
            Ok(files) => {
                lock(&self.ui).set_files(files);
                Ok(())
            }
            Err(problem) => self
                .screen
                .notice(&format!("@ cannot suggest files: {problem}")),
        }
    }

    fn rewind(&mut self) -> Result<(), String> {
        match self.app.session.rewind()? {
            Some(text) => {
                lock(&self.ui).set_line(&text);
                self.screen.notice(REWOUND)
            }
            None => self.screen.notice(NO_REWIND),
        }
    }
}
