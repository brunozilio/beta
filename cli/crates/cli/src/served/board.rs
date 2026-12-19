use crate::app::launcher;
use crate::app::plugins::BOARD;
use remote::daemon::Pages;
use remote::{Page, journal};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use web::Board;

pub struct Boarding {
    home: PathBuf,
    pages: Arc<dyn Pages>,
    port: Mutex<Option<u16>>,
    opened: AtomicBool,
}

fn port(address: &str) -> Option<u16> {
    let rest = address.rsplit(':').next()?;
    rest.split('/').next()?.parse().ok()
}

impl Boarding {
    pub fn new(home: &str, pages: Arc<dyn Pages>) -> Boarding {
        Boarding {
            home: PathBuf::from(home),
            pages,
            port: Mutex::new(None),
            opened: AtomicBool::new(false),
        }
    }

    fn open(&self, workspace: &str) -> Option<u16> {
        let alone = self.pages.running().is_empty();
        let address = self.pages.open(&Page {
            plugin: BOARD,
            workspace,
            environment: launcher::inherited(),
        });
        let found = match address {
            Ok(address) => port(&address),
            Err(problem) => {
                journal::note(&self.home, &problem);
                None
            }
        };
        if alone && found.is_some() {
            self.opened.store(true, Ordering::SeqCst);
        }
        *self.port.lock().unwrap_or_else(PoisonError::into_inner) = found;
        found
    }

    fn known(&self) -> Option<u16> {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn served(self: &Arc<Self>, workspace: &str) -> Board {
        let (board, folder) = (Arc::clone(self), workspace.to_string());
        thread::spawn(move || board.open(&folder));
        let (board, folder) = (Arc::clone(self), workspace.to_string());
        Arc::new(move |again| match again {
            true => board.open(&folder),
            false => board.known(),
        })
    }

    pub fn close(&self) {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner) = None;
        if self.opened.swap(false, Ordering::SeqCst) {
            let _ = self.pages.close(BOARD);
        }
    }
}

#[cfg(test)]
mod tests;
