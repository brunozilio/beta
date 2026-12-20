pub mod bundle;
mod calls;
mod config;
mod format;
mod frame;
mod position;
mod rpc;
mod server;
mod target;
#[cfg(test)]
pub(crate) mod testing;
mod tool;
mod uri;

#[cfg(test)]
mod tests;

use format::Sources;
use sdk::{Tool, ToolCtx};
use server::Server;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use config::{Entry, load};

const AFTER_EDIT_WAIT_MS: u64 = 5000;
const AFTER_EDIT_ERRORS: usize = 10;
const ERROR: usize = 1;
const UNTRUSTED: &str = "this folder is not trusted, so no language server starts in it; use grep and Read instead, or open the folder again and trust it";

#[derive(Default)]
struct Pool {
    entries: Vec<Entry>,
    running: Vec<Server>,
    untrusted: bool,
}

#[derive(Clone, Default)]
pub struct Servers(Arc<Mutex<Pool>>);

impl Servers {
    pub fn new(entries: Vec<Entry>) -> Servers {
        let pool = Pool {
            entries,
            running: Vec::new(),
            untrusted: false,
        };
        Servers(Arc::new(Mutex::new(pool)))
    }

    pub fn trusting(self, trusted: bool) -> Servers {
        self.held().untrusted = !trusted;
        self
    }

    pub fn configured(&self) -> bool {
        !self.held().entries.is_empty()
    }

    pub fn set(&self, entries: Vec<Entry>) {
        let mut pool = self.held();
        pool.running
            .retain(|server| entries.contains(&server.entry));
        pool.entries = entries;
    }

    fn held(&self) -> MutexGuard<'_, Pool> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn chosen(entries: &[Entry], root: &str, path: Option<&str>) -> Result<Entry, String> {
        let served = |path| entries.iter().find(|entry| entry.serves(path)).cloned();
        match (path, entries) {
            (_, []) => Err(
                "no language server is installed; use grep and Read instead".to_string(),
            ),
            (None, [only]) => Ok(only.clone()),
            (None, _) => Err(format!(
                "several language servers are configured: {}; pass a path so the right one answers",
                names(entries)
            )),
            (Some(path), _) => served(path).ok_or_else(|| {
                let shown = uri::inside(root, path).unwrap_or(path);
                format!(
                    "no language server is configured for {shown}; LSP serves {}; use grep for other files",
                    names(entries)
                )
            }),
        }
    }

    pub(crate) fn on<T>(
        &self,
        ctx: &ToolCtx,
        path: Option<&str>,
        work: impl FnOnce(&mut Server) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut pool = self.held();
        let entry = Servers::chosen(&pool.entries, ctx.root, path)?;
        let found = pool.running.iter().position(|server| server.entry == entry);
        let mut server = match found {
            Some(at) => pool.running.remove(at),
            None if pool.untrusted => return Err(UNTRUSTED.to_string()),
            None => Server::start(ctx, &entry)?,
        };
        let done = work(&mut server);
        if !server.broken {
            pool.running.push(server);
        }
        done
    }

    pub fn errors(&self, ctx: &ToolCtx, path: &str) -> Option<String> {
        let pool = self.held();
        Servers::chosen(&pool.entries, ctx.root, Some(path)).ok()?;
        drop(pool);
        self.on(ctx, Some(path), |server| reported(ctx, server, path))
            .ok()
            .flatten()
    }
}

fn names(entries: &[Entry]) -> String {
    let each = entries
        .iter()
        .map(|entry| format!("{} ({})", entry.language, entry.extensions.join(" ")));
    each.collect::<Vec<String>>().join(", ")
}

fn reported(ctx: &ToolCtx, server: &mut Server, path: &str) -> Result<Option<String>, String> {
    let uri = server.sync(ctx, path)?;
    let wait = server.entry.timeout_ms.min(AFTER_EDIT_WAIT_MS);
    let found = server.diagnostics(ctx, &uri, wait)?;
    let mut sources = Sources::new(ctx.files, ctx.root);
    let listed = format::problems(&mut sources, &uri, &found, ERROR, AFTER_EDIT_ERRORS);
    let language = &server.entry.language;
    Ok(listed.map(|listed| {
        format!("The {language} language server reports errors in this file after the change; fix them now:\n{listed}")
    }))
}

pub fn tools(servers: &Servers, bundled: bool) -> Vec<Box<dyn Tool>> {
    if !servers.configured() && !bundled {
        return Vec::new();
    }
    vec![Box::new(tool::CodeNav {
        servers: servers.clone(),
    })]
}
