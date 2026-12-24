use crate::Host;
use crate::console::Console;
use crate::extension::Extension;
use crate::plugins::Plugins;
use crate::slash;
use crate::views::connectors::catalog::Catalog;
use builtin::hooks::shelled::Shelled;
use builtin::modes::Current;
use builtin::signin::Signins;
use builtin::tools::connector;
use builtin::tools::lsp::bundle::Bundled;
use builtin::tools::run_command::Queue;
use harness::Session;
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
    pub limited: bool,
    pub visiting: bool,
    pub desk: std::sync::Arc<builtin::tools::workflow::Desk>,
    pub workflows: builtin::workflows::Found,
}

impl<'a> App<'a> {
    pub fn new(
        console: &'a dyn Console,
        host: &'a Host<'a>,
        (extension, plugins): (&'a dyn Extension, &'a dyn Plugins),
        (session, signins, shelled, services, languages, catalog, commands, mode): Started<'a>,
        interactive: bool,
    ) -> Self {
        let app = App {
            console,
            host,
            extension,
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

    pub fn menus(&self, models: &[String]) {
        slash::menus(self, models);
    }

    pub fn shell(&mut self, command: &str) -> Result<(), String> {
        let (console, host) = (self.console, self.host);
        let mut ran = None;
        console.working(&mut || ran = Some(crate::shell::run(host, command)))?;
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
        let said = format!("{SHELL_RESULT} {}\n{shown}", command.trim());
        self.console.print(&said)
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
