use super::launcher::AGENT_RUN;
use crate::screen::Screen;
use commands::{App, Remote, Running, Status};
use remote::process::{self, DAEMON, SESSION, TICKET};
use remote::{Joining, Origin, Viewer, address, files};
use std::env;
use std::io::Write;
use std::path::{Path, PathBuf};

const NO_ADDRESS: &str =
    "this computer has no network address; join a Wi-Fi network or a VPN and try again";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Started {
    Terminal,
    Daemon,
    Phone,
    Agent,
}

pub fn started() -> Started {
    match env::args().nth(1).as_deref() {
        Some(DAEMON) => Started::Daemon,
        Some(SESSION) => Started::Phone,
        Some(AGENT_RUN) => Started::Agent,
        _ => Started::Terminal,
    }
}

pub fn task() -> String {
    env::args().nth(2).unwrap_or_default()
}

pub fn daemon(home: &str) -> Result<(), String> {
    local::private_folder(Path::new(home))?;
    crate::watching::start(home);
    process::serve(Path::new(home))
}

pub struct Phone<'a, W: Write + Send + 'static> {
    pub screen: &'a Screen<W>,
    pub home: PathBuf,
}

fn linked(status: Status) -> remote::Status {
    remote::Status {
        title: status.title,
        workspace: status.workspace,
        model: status.model,
    }
}

impl<'a, W: Write + Send + 'static> Phone<'a, W> {
    pub fn new(screen: &'a Screen<W>, home: &str) -> Phone<'a, W> {
        Phone {
            screen,
            home: PathBuf::from(home),
        }
    }

    fn join(&self, session: &str, origin: Origin, status: Status) -> Result<(), String> {
        let ticket = env::var(TICKET).ok();
        let joining = Joining {
            home: &self.home,
            session,
            origin,
            ticket: ticket.as_deref().filter(|_| origin == Origin::Phone),
        };
        self.screen.remote.connect(&joining, linked(status))
    }
}

impl<W: Write + Send + 'static> Remote for Phone<'_, W> {
    fn start(&self, session: &str, status: Status) -> Result<String, String> {
        process::ensure(&self.home)?;
        if !self.screen.remote.linked() {
            self.join(session, Origin::Terminal, status)?;
        }
        let port = remote::phones(&self.home, true)?;
        let key = files::key(&self.home)?;
        let host = address::lan().ok_or(NO_ADDRESS)?;
        Ok(address::pairing(&host, port, &key))
    }

    fn watchers(&self) -> usize {
        self.screen.remote.watchers()
    }

    fn leave(&self) {
        self.screen.remote.unlink();
    }

    fn stop(&self) -> Result<(), String> {
        let home = self.home.to_string_lossy();
        if crate::watching::active(&local::files::Files, &home) {
            remote::phones(&self.home, false)?;
        } else {
            remote::stop(&self.home)?;
        }
        self.screen.remote.unlink();
        Ok(())
    }

    fn linked(&self) -> bool {
        self.screen.remote.linked()
    }

    fn paired(&self) -> bool {
        files::paired(&self.home)
    }

    fn headless(&self) -> bool {
        self.screen.remote.headless()
    }

    fn busy(&self, busy: bool) {
        self.screen.remote.busy(busy);
    }

    fn status(&self, status: Status) {
        self.screen.remote.status(linked(status));
    }

    fn sessions(&self) -> Vec<Running> {
        let listed = Viewer::connect(&self.home).and_then(|viewer| viewer.sessions());
        let each = |listed: remote::Listed| Running {
            id: listed.id,
            title: listed.title,
            state: listed.state,
        };
        listed.unwrap_or_default().into_iter().map(each).collect()
    }

    fn wake(&self) -> Result<(), String> {
        process::ensure(&self.home)
    }

    fn view(&self, workspace: &str, session: &str) -> Result<(), String> {
        process::ensure(&self.home)?;
        crate::watching::view(self.screen, &self.home, (workspace, session))
    }
}

pub fn join<W: Write + Send + 'static>(phone: &Phone<W>, app: &mut App) -> Result<(), String> {
    let status = commands::views::remote::status(app);
    phone.join(app.session.id(), Origin::Phone, status)
}
