use access::Principal;
use json::Value;
use remote::files;
use scim::{Directory, User};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use web::Standing;

const KEPT: &str = "directory.json";
const SIGNED: &str = "sso:";
const SHORTEST: usize = 32;

pub fn provisioning(user: &Value) -> Option<String> {
    let given = user.get("server")?.get("scim")?.as_str()?.trim();
    (!given.is_empty()).then(|| given.to_string())
}

pub fn token(
    user: &Value,
    secret: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<String>, String> {
    let Some(name) = provisioning(user) else {
        return Ok(None);
    };
    let token = secret(&name).ok_or(format!(
        "server.scim names the variable {name}, which is not set; set it, or make a token in Settings, Users"
    ))?;
    if token.len() < SHORTEST {
        return Err(format!(
            "the token in {name} must have at least {SHORTEST} characters"
        ));
    }
    Ok(Some(token))
}

pub struct Kept {
    pub home: PathBuf,
    writing: Mutex<()>,
    enforced: AtomicBool,
}

fn read(value: &Value) -> Option<User> {
    let text = |name: &str| {
        let found = value.get(name).and_then(Value::as_str);
        found.unwrap_or_default().to_string()
    };
    let user = User {
        id: text("id"),
        outside: text("externalId"),
        name: text("userName"),
        shown: text("displayName"),
        active: value.get("active") == Some(&Value::Bool(true)),
    };
    (!user.id.is_empty() && !user.name.is_empty()).then_some(user)
}

impl Kept {
    pub fn new(home: PathBuf) -> Kept {
        Kept {
            home,
            writing: Mutex::new(()),
            enforced: AtomicBool::new(false),
        }
    }

    pub fn enforce(&self, on: bool) {
        self.enforced.store(on, Ordering::SeqCst);
    }

    fn changed(&self, change: impl FnOnce(&mut Vec<User>)) -> Result<(), String> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.all();
        change(&mut all);
        let value = Value::Array(all.iter().map(User::value).collect());
        files::store(&self.home, KEPT, &value)
    }

    fn knows(&self, person: &Principal) -> bool {
        let Some(subject) = person.id.strip_prefix(SIGNED) else {
            return true;
        };
        let all = self.all();
        let own: Vec<&User> = all.iter().filter(|user| user.outside == subject).collect();
        if !subject.is_empty() && !own.is_empty() {
            return own.iter().all(|user| user.active);
        }
        let named = |user: &&User| user.name.eq_ignore_ascii_case(&person.name);
        all.iter().filter(named).any(|user| user.active)
    }

    fn cut(&self, user: &User) {
        let home = self.home.clone();
        let name = user.name.clone();
        std::thread::spawn(move || remote::dismiss(&home, &name));
    }
}

impl Directory for Kept {
    fn all(&self) -> Vec<User> {
        let kept = files::load(&self.home, KEPT);
        kept.as_array()
            .unwrap_or_default()
            .iter()
            .filter_map(read)
            .collect()
    }

    fn put(&self, user: User) -> Result<(), String> {
        if !user.active {
            self.cut(&user);
        }
        self.changed(|all| match all.iter_mut().find(|each| each.id == user.id) {
            Some(each) => *each = user,
            None => all.push(user),
        })
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        for user in self.all().iter().filter(|each| each.id == id) {
            self.cut(user);
        }
        self.changed(|all| all.retain(|each| each.id != id))
    }

    fn fresh_id(&self) -> Result<String, String> {
        files::fresh_key()
    }
}

pub fn standing(kept: Arc<Kept>) -> Standing {
    Arc::new(move |person| !kept.enforced.load(Ordering::SeqCst) || kept.knows(person))
}

#[cfg(test)]
mod tests;
