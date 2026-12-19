use super::health::answers;
use super::running::{self, Record, Starting};
use super::{found, offered};
use remote::Page;
use remote::daemon::Pages;
use remote::journal;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

const TICK: Duration = Duration::from_secs(10);
const MISSES: u32 = 3;
const STARTS: u32 = 3;
const STEADY: u32 = 30;

#[derive(Clone)]
struct Held {
    workspace: String,
    environment: Vec<(String, String)>,
    misses: u32,
    starts: u32,
    steady: u32,
}

impl Held {
    fn new(workspace: &str, environment: Vec<(String, String)>) -> Held {
        Held {
            workspace: workspace.to_string(),
            environment,
            misses: 0,
            starts: 0,
            steady: 0,
        }
    }
}

type Kept = HashMap<String, Held>;

pub struct Keeper {
    home: String,
    kept: Mutex<Kept>,
}

impl Keeper {
    pub fn new(home: &str) -> Keeper {
        Keeper {
            home: home.to_string(),
            kept: Mutex::new(HashMap::new()),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn note(&self, text: &str) {
        journal::note(Path::new(&self.home), text);
    }

    fn record(&self, plugin: &str) -> Option<(PathBuf, Record)> {
        let (folder, _) = found(&self.home, plugin).ok()?;
        let record = running::kept(&folder)?;
        Some((folder, record))
    }

    pub fn adopt(&self, environment: &[(String, String)]) {
        let mut kept = self.kept();
        for plugin in offered(&self.home) {
            if let Some((_, record)) = self.record(&plugin) {
                let held = Held::new(&record.workspace, environment.to_vec());
                self.note(&format!("took back the web page of {plugin}"));
                kept.insert(plugin, held);
            }
        }
    }

    pub fn watch(self: &Arc<Self>) {
        let keeper = Arc::clone(self);
        thread::spawn(move || {
            loop {
                thread::sleep(TICK);
                keeper.check();
            }
        });
    }

    fn start(&self, plugin: &str, held: &Held) -> Result<String, String> {
        let (folder, program) = found(&self.home, plugin)?;
        let record = running::start(&Starting {
            plugin,
            folder: &folder,
            program: &program,
            home: &self.home,
            workspace: &held.workspace,
            environment: &held.environment,
        })?;
        self.note(&format!(
            "started the web page of {plugin} on {}",
            record.address
        ));
        Ok(record.address)
    }

    pub fn check(&self) {
        let mut kept = self.kept();
        let plugins: Vec<String> = kept.keys().cloned().collect();
        for plugin in plugins {
            if let Some(held) = kept.get_mut(&plugin)
                && !self.checked(&plugin, held)
            {
                kept.remove(&plugin);
            }
        }
    }

    fn checked(&self, plugin: &str, held: &mut Held) -> bool {
        let record = self.record(plugin);
        if record
            .as_ref()
            .is_some_and(|(_, each)| answers(&each.address))
        {
            held.misses = 0;
            held.steady += 1;
            if held.steady >= STEADY {
                held.starts = 0;
            }
            return true;
        }
        held.steady = 0;
        held.misses += 1;
        if record.is_some() && held.misses < MISSES {
            return true;
        }
        if let Some((folder, record)) = record {
            running::stop(&folder, &record);
        }
        if held.starts >= STARTS {
            self.note(&format!("gave up on the web page of {plugin}"));
            return false;
        }
        held.misses = 0;
        held.starts += 1;
        if let Err(problem) = self.start(plugin, held) {
            self.note(&problem);
        }
        true
    }
}

impl Pages for Keeper {
    fn open(&self, page: &Page) -> Result<String, String> {
        let mut kept = self.kept();
        let (folder, program) = found(&self.home, page.plugin)?;
        if let Some(record) = running::kept(&folder) {
            let newer = record.build != running::build(&program) && !running::works(record.pid);
            if !newer && answers(&record.address) {
                let held = || Held::new(&record.workspace, page.environment.clone());
                kept.entry(page.plugin.to_string()).or_insert_with(held);
                return Ok(record.address);
            }
            running::stop(&folder, &record);
        }
        running::retire_former(&folder, &program);
        let held = Held::new(page.workspace, page.environment.clone());
        let address = self.start(page.plugin, &held)?;
        kept.insert(page.plugin.to_string(), held);
        Ok(address)
    }

    fn close(&self, plugin: &str) -> Result<bool, String> {
        let mut kept = self.kept();
        found(&self.home, plugin)?;
        kept.remove(plugin);
        let record = self.record(plugin);
        if let Some((folder, record)) = &record {
            running::stop(folder, record);
            self.note(&format!("stopped the web page of {plugin}"));
        }
        Ok(record.is_some())
    }

    fn close_all(&self) {
        for plugin in offered(&self.home) {
            let _ = self.close(&plugin);
        }
    }

    fn running(&self) -> Vec<String> {
        let offered = offered(&self.home);
        let records = offered.iter().filter_map(|plugin| self.record(plugin));
        records.map(|(_, record)| record.address).collect()
    }
}

#[cfg(test)]
mod tests;
