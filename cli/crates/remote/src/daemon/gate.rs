use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use super::Gateway;
use super::router::Router;
use crate::files::{self, Ports};

struct Held {
    port: Option<u16>,
    home: PathBuf,
    agent: u16,
    router: Router,
    gateway: Gateway,
}

#[derive(Clone)]
pub struct Gate(Arc<Mutex<Held>>);

pub struct Opening {
    pub home: PathBuf,
    pub agent: u16,
    pub router: Router,
    pub gateway: Gateway,
}

impl Gate {
    pub fn new(opening: Opening) -> Gate {
        Gate(Arc::new(Mutex::new(Held {
            port: None,
            home: opening.home,
            agent: opening.agent,
            router: opening.router,
            gateway: opening.gateway,
        })))
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn opened(&self) -> u16 {
        self.held().port.unwrap_or(0)
    }

    pub fn open(&self) -> Result<u16, String> {
        let mut held = self.held();
        if let Some(port) = held.port {
            return Ok(port);
        }
        let port = (held.gateway)(Some(held.agent))?;
        held.port = Some(port);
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
        if held.port.take().is_some() {
            (held.gateway)(None)?;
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
