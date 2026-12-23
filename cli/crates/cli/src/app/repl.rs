use super::Repl;
use crate::screen::{POLL, lock};
use std::io::Write;
use std::thread;
use std::time::{Duration, Instant};
use ui::terminal::Event;
use words::tr;

const MAIL_EVERY: Duration = Duration::from_secs(1);
const EMPTY_IDLE: Duration = Duration::from_secs(60);
const WATCHES_EVERY: Duration = Duration::from_secs(10);

type Dispatch = fn(&mut commands::App<'_>, &str) -> Result<(), String>;

impl<W: Write + Send + 'static> Repl<'_, W> {
    pub fn repl(&mut self) -> Result<(), String> {
        loop {
            let Some(text) = self.next_input()? else {
                return Ok(());
            };
            self.line(text.trim())?;
            if self.app.leaving {
                return Ok(());
            }
            self.moved()?;
        }
    }

    pub fn line(&mut self, text: &str) -> Result<(), String> {
        self.dispatched(text, commands::handle)
    }

    fn dispatched(&mut self, text: &str, dispatch: Dispatch) -> Result<(), String> {
        if let Some(trail) = self.screen.trail() {
            trail.line(self.app.session.id(), text);
            super::machine::seat(&mut self.app, &trail.by());
        }
        let done = dispatch(&mut self.app, text);
        if let Err(message) =
            done.or_else(|problem| commands::failed(&self.app, tr!("Error"), &problem))
        {
            self.screen.print(&tr!("error: {}", message))?;
        }
        self.app
            .remote
            .status(commands::views::remote::status(&self.app));
        Ok(())
    }

    pub fn watched(&mut self, run: (&str, &str)) -> Result<(), String> {
        self.leave_idle = Some(crate::watching::RUN_IDLE);
        match crate::watching::first(&self.app, run) {
            Ok(message) => {
                if let Some(trail) = self.screen.trail() {
                    trail.acting(crate::watching::by(run.0));
                }
                self.screen.echo(&message)?;
                self.dispatched(&message, commands::said)
            }
            Err(problem) => self
                .screen
                .print(&tr!("error: {}", words::translate(&problem))),
        }
    }

    fn next_input(&mut self) -> Result<Option<String>, String> {
        match self.take_queued()? {
            Some(queued) => Ok(Some(queued)),
            None => self.read(),
        }
    }

    fn take_queued(&mut self) -> Result<Option<String>, String> {
        let Some((who, queued)) = self.screen.queued()? else {
            return Ok(None);
        };
        self.screen.command_from(who);
        if !commands::quiet(&queued) {
            self.screen.echo(&queued)?;
        }
        Ok(Some(queued))
    }

    fn read(&mut self) -> Result<Option<String>, String> {
        let headless = self.screen.remote.headless();
        if !self.app.interactive && !headless {
            return lock(&self.ui).read_line();
        }
        self.list_files()?;
        self.prompt()?;
        let mut checked = Some(Instant::now());
        let mut quiet = Instant::now();
        loop {
            checked = self.mail(checked)?;
            if let Some(queued) = self.take_queued()? {
                return Ok(Some(queued));
            }
            self.screen.ordered()?;
            self.heed(headless)?;
            if headless && self.screen.remote.ended() {
                return Ok(None);
            }
            if self.screen.remote.watchers() > 0 {
                quiet = Instant::now();
            }
            if self.patience().is_some_and(|idle| quiet.elapsed() >= idle) {
                return Ok(None);
            }
            let Some((who, event)) = self.screen.poll(!headless)? else {
                thread::sleep(POLL);
                continue;
            };
            match event {
                Event::Line(text) => {
                    self.screen.command_from(who);
                    self.screen.acting(who);
                    if !commands::quiet(&text) {
                        self.screen.echo(&text)?;
                    }
                    return Ok(Some(text));
                }
                Event::Rewind => self.rewind(who)?,
                Event::Ask(request) => self.ask(who, &request)?,
                Event::Draft(request) => self.draft(who, &request),
                Event::Sessions => self.sessions(who)?,
                Event::Eof | Event::Interrupt if self.screen.holds(who) => return Ok(None),
                Event::CycleMode(mode) => self.screen.moved(mode)?,
                Event::Eof | Event::Interrupt | Event::Unqueue | Event::Tick => {}
            }
        }
    }

    fn patience(&self) -> Option<Duration> {
        let empty = super::phone::held() && self.app.session.messages().is_empty();
        self.leave_idle.map(|idle| match empty {
            true => EMPTY_IDLE,
            false => idle,
        })
    }

    fn mail(&mut self, checked: Option<Instant>) -> Result<Option<Instant>, String> {
        let Some(when) = checked else {
            return Ok(None);
        };
        if when.elapsed() < MAIL_EVERY {
            return Ok(Some(when));
        }
        let relay = builtin::background::Relay {
            files: self.app.host.lent.files,
            home: &self.app.host.home,
        };
        if relay.serve(self.app.session.id(), self.app.host.front) > 0 {
            self.prompt()?;
        }
        if !self.app.session.waiting() {
            return Ok(Some(Instant::now()));
        }
        self.screen.woken(true);
        let woken = self.app.wake();
        self.prompt()?;
        match woken.or_else(|problem| commands::failed(&self.app, tr!("Error"), &problem)) {
            Ok(()) => Ok(Some(Instant::now())),
            Err(message) => {
                self.screen.print(&tr!("error: {}", message))?;
                Ok(None)
            }
        }
    }

    fn heed(&mut self, headless: bool) -> Result<(), String> {
        if self.heeded.elapsed() < WATCHES_EVERY {
            return Ok(());
        }
        self.heeded = Instant::now();
        self.app
            .remote
            .status(commands::views::remote::status(&self.app));
        if headless && !self.screen.held() {
            return Ok(());
        }
        for note in crate::watching::needing(&self.app, &mut self.told) {
            self.screen.notice(&note)?;
        }
        Ok(())
    }

    fn sessions(&mut self, who: Option<u64>) -> Result<(), String> {
        if let Some(phone) = who {
            self.screen.remote.back(phone);
            return Ok(());
        }
        let shown = commands::views::fleet::sessions(&mut self.app, &[]);
        self.prompt()?;
        match shown {
            Ok(()) => Ok(()),
            Err(problem) => self
                .screen
                .brief(&tr!("Sessions: {}", words::translate(&problem))),
        }
    }

    fn moved(&mut self) -> Result<(), String> {
        if !self.screen.take_moving() {
            return Ok(());
        }
        let queued = self.screen.take_queue()?;
        let shown = commands::views::fleet::sessions(&mut self.app, &queued);
        match shown {
            Ok(()) => Ok(()),
            Err(problem) => self.screen.brief(&tr!("Sessions: {}", problem)),
        }
    }

    fn list_files(&self) -> Result<(), String> {
        match builtin::tools::workspace_files(self.app.host.lent.files, &self.app.host.root) {
            Ok(files) => self.screen.files(files),
            Err(problem) => self
                .screen
                .brief(&tr!("@ cannot suggest files: {}", problem)),
        }
    }

    fn ask(&mut self, who: Option<u64>, request: &str) -> Result<(), String> {
        match self.app.command_for(request) {
            Ok(Some(command)) => {
                self.screen.set_line(who, &format!("!{command}"));
                Ok(())
            }
            Ok(None) => self
                .screen
                .brief(tr!("No command for that; say it another way")),
            Err(problem) => commands::failed(&self.app, tr!("Error"), &problem),
        }
    }

    fn draft(&mut self, who: Option<u64>, request: &str) {
        let command = self.app.draft_command(request).ok().flatten();
        self.screen.offer_command(who, request, command.as_deref());
    }

    fn rewind(&mut self, who: Option<u64>) -> Result<(), String> {
        match self.app.session.rewind()? {
            Some(text) => {
                self.screen.set_line(who, &text);
                self.screen.brief(tr!(
                    "Rewound: your last message is back in the box. Files it changed stay as they are."
                ))
            }
            None => self.screen.brief(tr!("There is nothing to rewind.")),
        }
    }
}
