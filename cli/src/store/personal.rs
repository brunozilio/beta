use super::{JsonFiles, JsonVault, Store};
use crate::tools::environment::harmless;
use json::Value;
use sdk::ports::{Environment, Files, Vault};

mod entries;

use entries::{Entries, fields, named};

const PROVIDER: &str = "provider:";
const PROVIDERS: &str = "providers";
const CONNECTORS: &str = "connectors";
const OWN: [&str; 17] = [
    "model",
    "effort",
    "small_model",
    "small_effort",
    "plan_small_model",
    "plan_small_effort",
    "build_small_model",
    "build_small_effort",
    "execute_model",
    "execute_effort",
    "review_model",
    "review_effort",
    "language",
    "style",
    "suggest",
    "insights",
    "advisor",
];
const SEALED: &str = "veil";
const NOT_YOURS: &str = "this account belongs to the server; only an administrator disconnects it";
const NO_PROVIDERS: &str =
    "connecting your own AI accounts is off on this server; ask an administrator";
const NO_TOOLS: &str = "connecting your own tools is off on this server; ask an administrator";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Personal {
    pub id: String,
    pub folder: String,
    pub providers: bool,
    pub tools: bool,
    pub shared: bool,
    pub manages: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Own,
    Server,
}

impl Personal {
    pub fn read(given: &str) -> Result<Personal, String> {
        let value = json::parse(given)?;
        let allowed = |name: &str| value.get(name) == Some(&Value::Bool(true));
        let folder = value.get("folder").and_then(Value::as_str).unwrap_or("");
        if !folder.starts_with('/') {
            return Err("the folder of a person's accounts must be an absolute path".to_string());
        }
        let id = value.get("id").and_then(Value::as_str).unwrap_or("");
        Ok(Personal {
            id: id.to_string(),
            folder: folder.to_string(),
            providers: allowed("providers"),
            tools: allowed("tools"),
            shared: allowed("shared"),
            manages: allowed("manages"),
        })
    }

    fn connects(&self, name: &str) -> Result<(), String> {
        match name.starts_with(PROVIDER) {
            true if !self.providers => Err(NO_PROVIDERS.to_string()),
            false if !self.tools => Err(NO_TOOLS.to_string()),
            _ => Ok(()),
        }
    }

    pub fn vault<'a>(&self, files: &'a dyn Files, home: &str) -> PersonalVault<'a> {
        let at = |home: &str| JsonVault {
            files,
            home: home.to_string(),
        };
        PersonalVault {
            own: at(&self.folder),
            shared: at(home),
            person: self.clone(),
        }
    }

    pub fn store<'a>(&self, files: &'a dyn Files, home: &str) -> PersonalStore<'a> {
        PersonalStore {
            own: super::kept(files, &self.folder),
            shared: super::kept(files, home),
            vault: self.vault(files, home),
        }
    }
}

pub struct PersonalVault<'a> {
    own: JsonVault<'a>,
    shared: JsonVault<'a>,
    person: Personal,
}

impl PersonalVault<'_> {
    fn owned(&self, name: &str) -> Result<Option<Value>, String> {
        match self.person.connects(name) {
            Ok(()) => self.own.get(name),
            Err(_) => Ok(None),
        }
    }

    fn lent(&self, name: &str) -> Result<Option<Value>, String> {
        match self.person.shared && !self.replaced(name)? {
            true => self.shared.get(name),
            false => Ok(None),
        }
    }

    fn replaced(&self, name: &str) -> Result<bool, String> {
        let own = fields(super::kept(self.own.files, &self.own.home).config()?);
        let (kind, name) = match name.strip_prefix(PROVIDER) {
            Some(id) => (PROVIDERS, id),
            None => (CONNECTORS, name),
        };
        Ok(Entries::read(&own, kind).find(name).is_some())
    }
}

impl Vault for PersonalVault<'_> {
    fn get(&self, name: &str) -> Result<Option<Value>, String> {
        if name == SEALED {
            return self.shared.get(name);
        }
        match self.owned(name)? {
            Some(own) => Ok(Some(own)),
            None => self.lent(name),
        }
    }

    fn put(&self, name: &str, value: Option<&Value>) -> Result<(), String> {
        if name == SEALED {
            return self.shared.put(name, value);
        }
        let owned = self.own.get(name)?.is_some();
        let Some(value) = value else {
            return match owned {
                true => self.own.put(name, None),
                false if self.lent(name)?.is_some() => Err(NOT_YOURS.to_string()),
                false => Ok(()),
            };
        };
        self.person.connects(name)?;
        if self.lent(name)?.as_ref() == Some(value) {
            return match owned {
                true => self.own.put(name, None),
                false => Ok(()),
            };
        }
        self.own.put(name, Some(value))
    }

    fn renew(&self, name: &str, value: &Value) -> Result<(), String> {
        match self.owned(name)? {
            Some(_) => self.own.put(name, Some(value)),
            None if self.lent(name)?.is_some() => self.shared.put(name, Some(value)),
            None => Ok(()),
        }
    }
}

pub struct PersonalStore<'a> {
    own: JsonFiles<'a>,
    shared: JsonFiles<'a>,
    vault: PersonalVault<'a>,
}

impl PersonalStore<'_> {
    fn both(&self) -> Result<[Vec<(String, Value)>; 2], String> {
        Ok([fields(self.own.config()?), fields(self.shared.config()?)])
    }

    pub fn source(&self, kind: &str, name: &str) -> Result<Source, String> {
        let [own, _] = self.both()?;
        let held = Entries::read(&own, kind).find(name).is_some();
        Ok(if held { Source::Own } else { Source::Server })
    }

    fn merged(&self, kind: &str, own: &[(String, Value)], shared: &[(String, Value)]) -> Entries {
        let person = &self.vault.person;
        let allowed = if kind == PROVIDERS {
            person.providers
        } else {
            person.tools
        };
        let mut all = match person.shared {
            true => Entries::read(shared, kind),
            false => Entries::none(kind),
        };
        if allowed {
            all.lay(Entries::read(own, kind));
        }
        all
    }

    fn mine(
        &self,
        kind: &'static str,
        given: &[(String, Value)],
        [own, shared]: &[Vec<(String, Value)>; 2],
    ) -> Result<Entries, String> {
        let (own, shared) = (Entries::read(own, kind), Entries::read(shared, kind));
        let mut all = Entries::read(given, kind);
        let mut problem = None;
        all.keep(|name, value| {
            let Some(lent) = shared.find(name).filter(|_| self.vault.person.shared) else {
                return true;
            };
            let key = match kind {
                PROVIDERS => format!("{PROVIDER}{name}"),
                _ => name.to_string(),
            };
            let held = self.vault.own.get(&key).unwrap_or_else(|why| {
                problem = Some(why);
                None
            });
            let secret = self.vault.shared.get(&key).ok().flatten().is_some();
            own.find(name).is_some() || held.is_some() || (!secret && lent != value)
        });
        match problem {
            Some(why) => Err(why),
            None => Ok(all),
        }
    }
}

impl Store for PersonalStore<'_> {
    fn config(&self) -> Result<Option<Value>, String> {
        let [own, shared] = self.both()?;
        let mut all = shared.clone();
        for kind in [PROVIDERS, CONNECTORS] {
            let merged = self.merged(kind, &own, &shared);
            all.retain(|(name, _)| name != kind);
            all.push((kind.to_string(), merged.value()));
        }
        for name in OWN {
            if let Some(value) = named(&own, name) {
                all.retain(|(each, _)| each != name);
                all.push((name.to_string(), value.clone()));
            }
        }
        Ok(Some(Value::Object(all)))
    }

    fn save_config(&self, config: &Value) -> Result<(), String> {
        let given = fields(Some(config.clone()));
        let both = self.both()?;
        let mut mine = Vec::new();
        for name in OWN {
            let value = named(&given, name).filter(|value| named(&both[1], name) != Some(value));
            mine.extend(value.map(|value| (name.to_string(), value.clone())));
        }
        let person = &self.vault.person;
        for (kind, allowed) in [(PROVIDERS, person.providers), (CONNECTORS, person.tools)] {
            let entries = match allowed {
                true => self.mine(kind, &given, &both)?,
                false => Entries::read(&both[0], kind),
            };
            mine.push((kind.to_string(), entries.value()));
        }
        self.own.save_config(&Value::Object(mine))
    }

    fn location(&self) -> String {
        self.own.location()
    }
}

pub struct Unlent<'a> {
    pub real: &'a dyn Environment,
    pub lent: Option<Vec<String>>,
}

impl Environment for Unlent<'_> {
    fn var(&self, name: &str) -> Option<String> {
        let open = self
            .lent
            .as_ref()
            .is_none_or(|lent| harmless(name) || lent.iter().any(|each| each == name));
        self.real.var(name).filter(|_| open)
    }
}

#[cfg(test)]
mod tests;
