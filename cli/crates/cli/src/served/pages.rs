use super::site::{Served, remember};
use crate::app::plugins::{BOARD, Keeper};
use remote::Page;
use remote::daemon::{Pages, Web};
use std::path::PathBuf;
use std::sync::Arc;

pub struct Paged {
    pub home: PathBuf,
    pub keeper: Arc<Keeper>,
    pub site: Arc<Served>,
}

impl Pages for Paged {
    fn open(&self, page: &Page) -> Result<String, String> {
        if page.plugin != BOARD {
            return self.keeper.open(page);
        }
        let given = (page.workspace.to_string(), page.environment.clone());
        self.site.open_in(Some(given))
    }

    fn close(&self, plugin: &str) -> Result<bool, String> {
        if plugin != BOARD {
            return self.keeper.close(plugin);
        }
        let was = self.site.running().is_some();
        remember(&self.home, false)?;
        self.site.close();
        Ok(was)
    }

    fn close_all(&self) {
        self.keeper.close_all();
    }

    fn running(&self) -> Vec<String> {
        self.keeper.running()
    }
}
