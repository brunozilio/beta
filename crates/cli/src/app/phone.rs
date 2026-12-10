use super::launcher::AGENT_RUN;
use commands::{App, Remote, Status};
use remote::process::{self, DAEMON, SESSION, TICKET};
use remote::{Joining, Link, Origin, address, files};
use sdk::Message;
use std::env;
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
    process::serve(Path::new(home))
}

pub struct Phone<'a> {
    pub link: &'a Link,
    pub home: PathBuf,
}

fn linked(status: Status) -> remote::Status {
    remote::Status {
        title: status.title,
        workspace: status.workspace,
        model: status.model,
        effort: status.effort,
        mode: status.mode,
        context: status.context,
    }
}

impl<'a> Phone<'a> {
    pub fn new(link: &'a Link, home: &str) -> Phone<'a> {
        Phone {
            link,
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
        self.link.connect(&joining, linked(status))
    }
}

impl Remote for Phone<'_> {
    fn start(&self, session: &str, messages: &[Message], status: Status) -> Result<String, String> {
        process::ensure(&self.home)?;
        if !self.link.linked() {
            self.link.seed(remote::history(messages));
            self.join(session, Origin::Terminal, status)?;
        }
        let ports = files::read_ports(&self.home)
            .ok_or("the remote daemon stopped; run /remote-control again")?;
        let key = files::key(&self.home)?;
        let host = address::lan().ok_or(NO_ADDRESS)?;
        Ok(address::pairing(&host, ports.phone, &key))
    }

    fn watchers(&self) -> usize {
        self.link.watchers()
    }

    fn leave(&self) {
        self.link.unlink();
    }

    fn stop(&self) -> Result<(), String> {
        remote::stop(&self.home)?;
        self.link.unlink();
        Ok(())
    }

    fn linked(&self) -> bool {
        self.link.linked()
    }

    fn headless(&self) -> bool {
        self.link.headless()
    }

    fn said(&self, text: &str) {
        self.link.said(text);
    }

    fn busy(&self, busy: bool) {
        self.link.busy(busy);
    }

    fn status(&self, status: Status) {
        self.link.status(linked(status));
    }
}

pub fn join(phone: &Phone, app: &mut App) -> Result<(), String> {
    commands::views::remote::offer_models(app);
    let status = commands::views::remote::status(app);
    phone.join(app.session.id(), Origin::Phone, status)
}
