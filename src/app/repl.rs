use super::{App, POLL};
use crate::commands;
use crate::screen::lock;
use std::io::Write;
use std::sync::atomic::Ordering;
use std::thread;
use ui::terminal::Event;

const NO_REWIND: &str = "There is nothing to rewind.";
const REWOUND: &str =
    "Rewound: your last message is back in the box. Files it changed stay as they are.";

impl<W: Write + Send> App<'_, W> {
    pub fn repl(&mut self) -> Result<(), String> {
        loop {
            let Some(text) = self.next_input()? else {
                return Ok(());
            };
            let input = text.trim();
            if input == "/exit" {
                return Ok(());
            }
            if let Err(message) = commands::handle(self, input) {
                lock(&self.ui).print(&format!("error: {message}"))?;
            }
        }
    }

    fn next_input(&mut self) -> Result<Option<String>, String> {
        let Some(queued) = self.queue.pop_front() else {
            return self.read();
        };
        let mut term = lock(&self.ui);
        term.set_queued(self.queue.iter().cloned().collect())?;
        if !commands::quiet(&queued) {
            term.print(&format!("> {queued}"))?;
        }
        Ok(Some(queued))
    }

    fn read(&mut self) -> Result<Option<String>, String> {
        if !self.interactive {
            return lock(&self.ui).read_line();
        }
        self.list_files()?;
        lock(&self.ui).prompt(&self.hint())?;
        loop {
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
                Event::CycleMode(mode) => self.session.mode().store(mode, Ordering::SeqCst),
                Event::Unqueue | Event::Tick => thread::sleep(POLL),
            }
        }
    }

    fn list_files(&self) -> Result<(), String> {
        match builtin::tools::workspace_files(self.host.files, &self.host.root) {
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
        match self.session.rewind()? {
            Some(text) => {
                lock(&self.ui).set_line(&text);
                self.screen.notice(REWOUND)
            }
            None => self.screen.notice(NO_REWIND),
        }
    }
}
