use crate::machine::Programs;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNT: AtomicU64 = AtomicU64::new(0);

pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let count = COUNT.fetch_add(1, Ordering::SeqCst);
        let named = format!("board-{name}-{}-{count}", std::process::id());
        let path = std::env::temp_dir().join(named);
        fs::create_dir_all(&path).unwrap();
        Scratch(path.canonicalize().unwrap())
    }

    pub fn write(&self, name: &str, text: &str) {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap_or_default()
    }

    pub fn text(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn environment() -> Vec<(String, String)> {
    let mut given = vec![("PATH".to_string(), std::env::var("PATH").unwrap())];
    for name in ["NAME", "EMAIL"] {
        for who in ["AUTHOR", "COMMITTER"] {
            given.push((format!("GIT_{who}_{name}"), "t@t".to_string()));
        }
    }
    given.push(("GIT_CONFIG_GLOBAL".to_string(), "/dev/null".to_string()));
    given
}

pub fn programs() -> Programs {
    Programs::new(environment())
}

pub fn repository(path: &Path) {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("a.ts"), "one\n").unwrap();
    for line in [
        &["git", "init", "--quiet", "-b", "main"][..],
        &["git", "add", "a.ts"],
        &["git", "commit", "--quiet", "-m", "start"],
    ] {
        let ran = programs().run(line, path);
        assert!(ran.ok, "{}", ran.err);
    }
}

pub fn parsed(text: &str) -> json::Value {
    json::parse(text).unwrap()
}

#[derive(Default)]
pub struct Folk(pub std::sync::Mutex<Vec<access::Member>>);

impl Folk {
    pub fn with(people: &[(&str, access::Role)]) -> Folk {
        let each = |(name, role): &(&str, access::Role)| access::Member {
            name: name.to_string(),
            role: *role,
            active: true,
            password: true,
            passkeys: 0,
        };
        Folk(std::sync::Mutex::new(people.iter().map(each).collect()))
    }

    fn changed(&self, name: &str, change: impl FnOnce(&mut access::Member)) -> Result<(), String> {
        let mut all = self.0.lock().unwrap();
        let mut next = all.clone();
        let found = next.iter_mut().find(|each| each.name == name);
        change(found.ok_or("nobody named that")?);
        let leading = next
            .iter()
            .filter(|each| each.role == access::Role::Admin && each.active);
        if leading.count() == 0 {
            return Err("keep at least one active administrator".to_string());
        }
        *all = next;
        Ok(())
    }
}

impl access::People for Folk {
    fn all(&self) -> Vec<access::Member> {
        self.0.lock().unwrap().clone()
    }

    fn assign(&self, name: &str, role: access::Role) -> Result<(), String> {
        self.changed(name, |each| each.role = role)
    }

    fn admit(&self, name: &str, active: bool) -> Result<(), String> {
        self.changed(name, |each| each.active = active)
    }

    fn invite(&self, name: &str, role: access::Role) -> Result<String, String> {
        let mut all = self.0.lock().unwrap();
        if all.iter().any(|each| each.name == name) {
            return Err(format!("{name} already has access; remove it first"));
        }
        all.extend(Folk::with(&[(name, role)]).0.into_inner().unwrap());
        Ok("k".repeat(32))
    }
}
