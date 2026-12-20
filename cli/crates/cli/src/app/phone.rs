use super::launcher::{self, AGENT_RUN};
use crate::screen::Screen;
use commands::{App, Handoff, Remote, Running, Status};
use remote::process::{self, FORMER_DAEMON, SESSION};
use remote::{Joining, Origin, Task, Viewer, address, files};
use std::env;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use words::tr;

mod serving;

pub use serving::daemon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Started {
    Terminal,
    Daemon,
    Phone,
    Agent,
}

pub fn started() -> Started {
    match env::args().nth(1).as_deref() {
        Some(FORMER_DAEMON) => Started::Daemon,
        Some(SESSION) => Started::Phone,
        Some(AGENT_RUN) => Started::Agent,
        _ => Started::Terminal,
    }
}

pub fn held() -> bool {
    env::var_os(process::held()).is_some()
}

pub fn task() -> String {
    env::args().nth(2).unwrap_or_default()
}

pub struct Phone<'a, W: Write + Send + 'static> {
    pub screen: &'a Screen<W>,
    pub home: PathBuf,
    origin: Origin,
    kept: AtomicBool,
}

fn linked(status: Status) -> remote::Status {
    remote::Status {
        title: status.title,
        workspace: status.workspace,
        model: status.model,
        said: status.said,
        outcome: status.outcome,
    }
}

impl<'a, W: Write + Send + 'static> Phone<'a, W> {
    pub fn new(screen: &'a Screen<W>, home: &str, started: Started) -> Phone<'a, W> {
        let origin = match started {
            Started::Phone => Origin::Phone,
            _ => Origin::Terminal,
        };
        let home_path = PathBuf::from(home);
        screen
            .remote
            .revived_by(Arc::new(move || process::revive(&home_path)));
        Phone {
            screen,
            home: PathBuf::from(home),
            origin,
            kept: AtomicBool::new(false),
        }
    }

    pub fn keep(&self, status: Status) -> Result<(), String> {
        self.kept.store(true, Ordering::SeqCst);
        process::ensure(&self.home)?;
        self.relink(status)
    }

    fn seated(&self) -> Result<u64, String> {
        let seated = self
            .screen
            .commander()
            .filter(|who| self.screen.holds(Some(*who)));
        seated.ok_or_else(commands::unseated)
    }

    fn relink(&self, status: Status) -> Result<(), String> {
        self.screen.remote.unlink();
        let session = status.session.clone();
        self.join(&session, self.origin, status)
    }

    fn join(&self, session: &str, origin: Origin, status: Status) -> Result<(), String> {
        let ticket = env::var(process::ticket()).ok();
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
        if self.screen.remote.session().as_deref() != Some(session) {
            self.keep(status)?;
        }
        let port = remote::phones(&self.home, true)?;
        let key = files::key(&self.home)?;
        let host = address::lan().ok_or(tr!(
            "this computer has no network address; join a Wi-Fi network or a VPN and try again"
        ))?;
        Ok(address::pairing(&host, port, &key))
    }

    fn watchers(&self) -> usize {
        self.screen.remote.followers()
    }

    fn leave(&self) {
        self.screen.remote.release();
    }

    fn stop(&self) -> Result<(), String> {
        remote::phones(&self.home, false)?;
        self.screen.remote.release();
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
        let same = self.screen.remote.session().as_deref() == Some(status.session.as_str());
        if same {
            self.screen.remote.status(linked(status));
        } else if self.screen.remote.linked() {
            let session = status.session.clone();
            self.screen.remote.rename(&session, linked(status));
        } else if self.screen.remote.ended() {
            self.kept.store(false, Ordering::SeqCst);
        } else if self.kept.load(Ordering::SeqCst) {
            let relinked = process::revive(&self.home).and_then(|()| self.relink(status));
            self.kept.store(relinked.is_ok(), Ordering::SeqCst);
        }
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

    fn retreat(&self) -> Result<(), String> {
        match self.screen.commander() {
            Some(phone) => {
                self.screen.remote.back(phone);
                Ok(())
            }
            None => Err(tr!("This session already runs in the background.").to_string()),
        }
    }

    fn connect(&self, address: &str) -> Result<(), String> {
        let phone = self.seated()?;
        self.screen.remote.connect_to(phone, address);
        Ok(())
    }

    fn disconnect(&self) -> Result<(), String> {
        let phone = self.seated()?;
        self.screen.remote.disconnect(phone);
        Ok(())
    }

    fn view(&self, workspace: &str, session: &str) -> Result<(), String> {
        if let Some(phone) = self.screen.commander() {
            self.screen.remote.visit(phone, workspace, session);
            return Ok(());
        }
        process::ensure(&self.home)?;
        crate::watching::view(self.screen, &self.home, (workspace, session))
    }

    fn background(&self, handoff: &Handoff) -> Result<(), String> {
        process::ensure(&self.home)?;
        let viewer = Viewer::connect(&self.home)?.carrying(launcher::inherited());
        if !handoff.resume.is_empty() {
            self.screen.remote.unlink();
        }
        viewer.start(&Task {
            workspace: handoff.workspace,
            resume: handoff.resume,
            prompt: handoff.prompt,
            held: false,
        })?;
        viewer.started().map(|_| ())
    }

    fn fleet(&self, status: Status, moved: &str) -> Result<(), String> {
        if self.screen.remote.session().as_deref() != Some(status.session.as_str()) {
            self.keep(status.clone())?;
        }
        crate::fleet::show(self.screen, &self.home, &status, moved)
    }
}

pub fn join<W: Write + Send + 'static>(phone: &Phone<W>, app: &mut App) -> Result<(), String> {
    phone.keep(commands::views::remote::status(app))
}
