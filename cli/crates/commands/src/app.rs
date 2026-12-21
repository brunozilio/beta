use crate::Host;
use crate::console::{Console, Tone};
use crate::extension::Extension;
use crate::plugins::Plugins;
use crate::remote::Remote;
use crate::slash;
use crate::views::connectors::catalog::Catalog;
use builtin::hooks::shelled::Shelled;
use builtin::modes::Current;
use builtin::signin::Signins;
use builtin::tools::connector;
use builtin::tools::lsp::bundle::Bundled;
use builtin::tools::run_command::Queue;
use harness::{Glance, Session};
use sdk::front::Show;
use words::tr;

pub type Started<'a> = (
    Session<'a>,
    Signins<'a>,
    Shelled,
    connector::Shared,
    Bundled,
    Catalog,
    Queue,
    Current,
);

const SHELL_RESULT: &str = "!";

pub struct App<'a> {
    pub console: &'a dyn Console,
    pub host: &'a Host<'a>,
    pub extension: &'a dyn Extension,
    pub remote: &'a dyn Remote,
    pub voice: &'a dyn crate::voice::Voice,
    pub plugins: &'a dyn Plugins,
    pub session: Session<'a>,
    pub signins: Signins<'a>,
    pub shelled: Shelled,
    pub services: connector::Shared,
    pub languages: Bundled,
    pub catalog: Catalog,
    pub commands: Queue,
    pub mode: Current,
    pub insights: crate::side::Insights,
    pub interactive: bool,
    pub leaving: bool,
    pub limited: bool,
    pub visiting: bool,
    pub desk: std::sync::Arc<builtin::tools::workflow::Desk>,
    pub workflows: builtin::workflows::Found,
}

impl<'a> App<'a> {
    pub fn new(
        console: &'a dyn Console,
        host: &'a Host<'a>,
        (extension, remote, plugins): (&'a dyn Extension, &'a dyn Remote, &'a dyn Plugins),
        (session, signins, shelled, services, languages, catalog, commands, mode): Started<'a>,
        interactive: bool,
    ) -> Self {
        let app = App {
            console,
            host,
            extension,
            remote,
            voice: &crate::voice::MUTE,
            plugins,
            session,
            signins,
            shelled,
            services,
            languages,
            catalog,
            commands,
            mode,
            insights: crate::side::Insights::default(),
            interactive,
            leaving: false,
            limited: false,
            visiting: false,
            desk: Default::default(),
            workflows: Default::default(),
        };
        app.menus(&[]);
        app
    }

    pub fn kept(&self) -> builtin::store::JsonFiles<'a> {
        builtin::store::kept(self.host.lent.files, &self.host.home)
    }

    pub fn menus(&self, models: &[sdk::Model]) {
        slash::menus(self, &slash::listed(models));
    }

    pub fn shell(&mut self, command: &str) -> Result<(), String> {
        let (console, host) = (self.console, self.host);
        let glance = self.session.glance();
        let mut ran = None;
        let seen = (&glance, &self.mode, self.host.home.as_str());
        busy(console, seen, &mut || {
            ran = Some(crate::shell::run(host, command))
        })?;
        let Some(ran) = ran.transpose()? else {
            return Ok(());
        };
        self.shelled.record(command.trim(), &ran.shown);
        let shown = if ran.shown.is_empty() {
            tr!("(no output)")
        } else {
            &ran.shown
        };
        if self.interactive {
            self.host.front.show(&Show::Result {
                id: "",
                name: SHELL_RESULT,
                ok: ran.ok,
                text: shown,
                preview: None,
            });
            return self.next_command();
        }
        let output = self.console.tone(Tone::Dim, shown);
        self.console.print(&format!(
            "{} {}\n{output}",
            self.console.tone(Tone::Bold, "!"),
            command.trim(),
        ))
    }

    pub fn command_for(&mut self, request: &str) -> Result<Option<String>, String> {
        self.ask_command(request, false)
    }

    pub fn draft_command(&mut self, request: &str) -> Result<Option<String>, String> {
        if !crate::switches::on(&self.session, crate::switches::SUGGEST) {
            return Ok(None);
        }
        self.ask_command(request, true)
    }

    fn ask_command(&mut self, request: &str, quiet: bool) -> Result<Option<String>, String> {
        let (console, session) = (self.console, &mut self.session);
        let platform = &self.host.platform;
        let mut command = None;
        let last = self.shelled.last();
        let asked = (platform, last.as_deref(), request);
        let mut work = || command = Some(crate::side::command_for(session, asked));
        if quiet {
            console.quietly(&mut work)?;
        } else {
            console.working(&mut work)?;
        }
        command.transpose().map(Option::flatten)
    }

    fn next_command(&mut self) -> Result<(), String> {
        if !crate::switches::on(&self.session, crate::switches::SUGGEST) {
            return Ok(());
        }
        let (console, session) = (self.console, &mut self.session);
        let mut next = None;
        let ran = self.shelled.untold();
        console.working(&mut || next = crate::side::suggest(session, &ran).ok().flatten())?;
        match next {
            Some(next) => self.console.suggest(&next),
            None => Ok(()),
        }
    }
}

pub(crate) fn busy(
    console: &dyn Console,
    seen: (&Glance, &Current, &str),
    work: &mut dyn FnMut(),
) -> Result<(), String> {
    let aside = |console: &dyn Console, line: &str| slash::beside(console, seen, line);
    console.working_beside(work, &aside)
}
