use crate::console::{Console, Tone};
use crate::extension::Extension;
use crate::remote::Remote;
use crate::slash;
use builtin::tools::connector;
use builtin::tools::lsp::bundle::Bundled;
use harness::{Host, Session};
use sys::tr;

pub struct App<'a> {
    pub console: &'a dyn Console,
    pub host: &'a Host<'a>,
    pub extension: &'a dyn Extension,
    pub remote: &'a dyn Remote,
    pub session: Session<'a>,
    pub services: connector::Shared,
    pub languages: Bundled,
    pub interactive: bool,
    pub leaving: bool,
}

impl<'a> App<'a> {
    pub fn new(
        console: &'a dyn Console,
        host: &'a Host<'a>,
        (extension, remote): (&'a dyn Extension, &'a dyn Remote),
        (session, services, languages): (Session<'a>, connector::Shared, Bundled),
        interactive: bool,
    ) -> Self {
        let app = App {
            console,
            host,
            extension,
            remote,
            session,
            services,
            languages,
            interactive,
            leaving: false,
        };
        app.menus(&[]);
        app
    }

    pub fn menus(&self, models: &[String]) {
        slash::menus(self, models);
    }

    pub fn shell(&mut self, command: &str) -> Result<(), String> {
        let (console, session) = (self.console, &mut self.session);
        let mut ran = None;
        console.working(&mut || ran = Some(session.shell(command)))?;
        let output = ran.unwrap_or_else(|| Ok(String::new()))?;
        let shown = if output.is_empty() {
            tr!("(no output)")
        } else {
            &output
        };
        let output = self.console.tone(Tone::Dim, shown);
        if self.interactive {
            return self.console.print(&output);
        }
        self.console.print(&format!(
            "{} {}\n{output}",
            self.console.tone(Tone::Bold, "!"),
            command.trim(),
        ))
    }

    pub fn context_percent(&self) -> u64 {
        let window = self.session.window().max(1);
        (self.session.used() * 100 / window).min(100)
    }
}
