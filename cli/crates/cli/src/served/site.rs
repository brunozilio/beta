use access::{Principal, SignOn};
use builtin::store::Store;
use httpd::Server;
use json::Value;
use remote::daemon::Web;
use remote::{audit, files, journal, people};
use sdk::ports::{Clock, Http, Random};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use web::{Door, Site};

const KEPT: &str = "web.json";
const ADDRESS: &str = "127.0.0.1:4749";

pub struct Settings {
    pub address: String,
    pub url: Option<String>,
}

pub fn settings(config: &Value) -> Settings {
    let server = config.get("server");
    let text = |name: &str| {
        let found = server.and_then(|server| server.get(name));
        let found = found.and_then(Value::as_str).map(str::trim);
        found.filter(|text| !text.is_empty()).map(str::to_string)
    };
    let url = text("url").map(|url| url.trim_end_matches('/').to_string());
    Settings {
        address: text("address").unwrap_or_else(|| ADDRESS.to_string()),
        url,
    }
}

fn sign_on(user: &Value, url: Option<&str>) -> Result<Option<Arc<dyn SignOn>>, String> {
    let Some(given) = user.get("server").and_then(|server| server.get("sso")) else {
        return Ok(None);
    };
    let url = url.ok_or("server.sso needs server.url, the address people open")?;
    let variable = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let settings = sso::Settings::read(given, &variable)?;
    let ports = (
        Arc::new(local::http::Http) as Arc<dyn Http>,
        Arc::new(local::clock::Clock) as Arc<dyn Clock>,
        Arc::new(local::random::Random) as Arc<dyn Random>,
    );
    let oidc = sso::Oidc::new(settings, format!("{url}/api/sso/back"), ports);
    Ok(Some(Arc::new(oidc)))
}

pub fn remember(home: &Path, on: bool) -> Result<(), String> {
    let value = Value::Object(vec![("on".to_string(), Value::Bool(on))]);
    files::store(home, KEPT, &value)
}

fn remembered(home: &Path) -> bool {
    files::load(home, KEPT).get("on") == Some(&Value::Bool(true))
}

struct Running {
    server: Server,
    url: String,
}

pub struct Served {
    home: PathBuf,
    pub door: Door,
    agent: OnceLock<u16>,
    running: Mutex<Option<Running>>,
}

impl Served {
    pub fn new(home: &str) -> Served {
        let home = PathBuf::from(home);
        let identity = people::Keyed { home: home.clone() };
        Served {
            home,
            door: Door::new(Arc::new(identity)),
            agent: OnceLock::new(),
            running: Mutex::new(None),
        }
    }

    fn running(&self) -> MutexGuard<'_, Option<Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn begin(&self, agent: u16) {
        let _ = self.agent.set(agent);
        if remembered(&self.home)
            && let Err(problem) = self.start()
        {
            journal::note(&self.home, &problem);
        }
    }

    fn start(&self) -> Result<String, String> {
        let mut running = self.running();
        if let Some(running) = running.as_ref() {
            return Ok(running.url.clone());
        }
        let home = self.home.to_string_lossy();
        let (store, _) = crate::app::machine::stores(&home);
        crate::app::machine::speak(&store);
        let user = store.config()?.unwrap_or(Value::Null);
        let Settings { address, url } = settings(&user);
        let sign_on = sign_on(&user, url.as_deref())?;
        let home = self.home.clone();
        let noted = move |who: &str, what: &str| audit::note(&home, (who, who), what, &[]);
        let agent = self.agent.get().copied();
        let server = web::serve(Site {
            address,
            url: url.clone(),
            door: self.door.clone(),
            sign_on,
            noted: Box::new(noted),
            daemon: agent.ok_or("the daemon is still starting; try again")?,
        })?;
        let url = url.unwrap_or_else(|| format!("http://127.0.0.1:{}", server.port));
        journal::note(&self.home, &format!("serving the web on {url}"));
        *running = Some(Running {
            server,
            url: url.clone(),
        });
        Ok(url)
    }
}

impl Web for Served {
    fn open(&self) -> Result<String, String> {
        let url = self.start()?;
        remember(&self.home, true)?;
        let code = self.door.code(Principal::owner())?;
        Ok(format!("{url}/#code={code}"))
    }

    fn close(&self) {
        if let Some(running) = self.running().take() {
            running.server.stop();
            journal::note(&self.home, "stopped serving the web");
        }
    }

    fn running(&self) -> Option<String> {
        self.running().as_ref().map(|running| running.url.clone())
    }
}

#[cfg(test)]
mod tests;
