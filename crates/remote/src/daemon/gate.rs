use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use super::Launch;
use super::phones::handler;
use super::router::Router;
use crate::files::{self, Ports};

const PHONE_WORKERS: usize = 4;

struct Held {
    server: Option<httpd::Server>,
    home: PathBuf,
    address: String,
    agent: u16,
    router: Router,
    key: String,
    launch: Launch,
}

#[derive(Clone)]
pub struct Gate(Arc<Mutex<Held>>);

pub struct Opening {
    pub home: PathBuf,
    pub address: String,
    pub agent: u16,
    pub router: Router,
    pub key: String,
    pub launch: Launch,
}

impl Gate {
    pub fn new(opening: Opening) -> Gate {
        Gate(Arc::new(Mutex::new(Held {
            server: None,
            home: opening.home,
            address: opening.address,
            agent: opening.agent,
            router: opening.router,
            key: opening.key,
            launch: opening.launch,
        })))
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn open(&self) -> Result<u16, String> {
        let mut held = self.held();
        if let Some(server) = &held.server {
            return Ok(server.port);
        }
        let serving = handler(held.router.clone(), held.key.clone(), held.launch.clone());
        let server = httpd::serve(&held.address, PHONE_WORKERS, serving)?;
        let port = server.port;
        held.server = Some(server);
        files::write_ports(
            &held.home,
            Ports {
                phone: port,
                agent: held.agent,
            },
        )?;
        Ok(port)
    }

    pub fn close(&self) -> Result<(), String> {
        let mut held = self.held();
        if let Some(server) = held.server.take() {
            server.stop();
        }
        held.router.drop_phones();
        files::write_ports(
            &held.home,
            Ports {
                phone: 0,
                agent: held.agent,
            },
        )
    }
}
