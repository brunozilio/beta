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
        match text.starts_with("#!") {
            true => program(&file, text),
            false => fs::write(file, text).unwrap(),
        }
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

fn program(path: impl AsRef<std::ffi::OsStr>, script: &str) {
    let mut writer = std::process::Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut writer.stdin.take().unwrap(), script.as_bytes()).unwrap();
    assert!(writer.wait().unwrap().success());
}

pub fn environment() -> Vec<(String, String)> {
    let mut given = vec![("PATH".to_string(), std::env::var("PATH").unwrap())];
    for name in ["NAME", "EMAIL"] {
        for who in ["AUTHOR", "COMMITTER"] {
            given.push((format!("GIT_{who}_{name}"), "t@t".to_string()));
        }
    }
    given.push(("GIT_CONFIG_GLOBAL".to_string(), "/dev/null".to_string()));
    given.push(("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()));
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

pub fn card(fields: &str) -> crate::card::Card {
    let mut card = crate::card::Card::blank("c", Vec::new());
    if let json::Value::Object(fields) = parsed(fields) {
        for (name, value) in fields {
            card.set(&name, value);
        }
    }
    card
}

pub fn modeled(line: (&str, &str), body: &str) -> String {
    let mut body_now = match json::parse(body) {
        Ok(value) if line == ("POST", "/api/cards") && value.get("model").is_none() => value,
        _ => return body.to_string(),
    };
    crate::value::set(&mut body_now, "model", crate::value::string("a:one"));
    body_now.to_json()
}

pub fn read_from(board: &crate::Board, path: &str, body: &str) -> String {
    let id = path.strip_prefix("/api/cards/");
    let id = id.and_then(|rest| rest.strip_suffix("/answer"));
    let (Some(id), Ok(mut given)) = (id, json::parse(body)) else {
        return body.to_string();
    };
    let card = board.flow.store.get(id);
    let asked = crate::value::whole(&given, "asked");
    let ask = card
        .as_ref()
        .and_then(|card| crate::asks::pending(card, asked));
    if let Some(ask) = ask.filter(|_| given.get("item").is_none()) {
        let item = crate::value::text(ask, "id");
        crate::value::set(&mut given, "item", crate::value::string(item));
    }
    given.to_json()
}

#[derive(Default)]
pub struct Folk(
    pub std::sync::Mutex<Vec<access::Member>>,
    pub std::sync::Mutex<Vec<(access::Profile, Vec<u8>)>>,
    pub std::sync::Mutex<Vec<String>>,
);

impl Folk {
    pub fn with(people: &[(&str, access::Role)]) -> Folk {
        let each = |(name, role): &(&str, access::Role)| access::Member {
            name: name.to_string(),
            role: *role,
            active: true,
            password: true,
        };
        Folk(
            std::sync::Mutex::new(people.iter().map(each).collect()),
            std::sync::Mutex::default(),
            std::sync::Mutex::default(),
        )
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
        if !name.starts_with("sso:") {
            return self.changed(name, |each| each.active = active);
        }
        let mut barred = self.2.lock().unwrap();
        barred.retain(|each| each != name);
        if !active {
            barred.push(name.to_string());
        }
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        if !name.starts_with("sso:") {
            self.changed(name, |each| each.active = false)?;
        }
        self.0.lock().unwrap().retain(|each| each.name != name);
        self.1.lock().unwrap().retain(|(each, _)| each.id != name);
        Ok(())
    }

    fn barred(&self) -> Vec<String> {
        self.2.lock().unwrap().clone()
    }

    fn invite(&self, name: &str, role: access::Role) -> Result<String, String> {
        let mut all = self.0.lock().unwrap();
        if all.iter().any(|each| each.name == name) {
            return Err(format!("{name} already has access; remove it first"));
        }
        all.extend(Folk::with(&[(name, role)]).0.into_inner().unwrap());
        Ok("k".repeat(32))
    }

    fn profiles(&self) -> Vec<access::Profile> {
        let kept = self.1.lock().unwrap();
        kept.iter().map(|(profile, _)| profile.clone()).collect()
    }

    fn present(&self, id: &str, name: &str) -> Result<(), String> {
        self.profiled(id, |profile, _| profile.name = name.trim().to_string());
        Ok(())
    }

    fn photo(&self, id: &str) -> Option<Vec<u8>> {
        let kept = self.1.lock().unwrap();
        let found = kept.iter().find(|(profile, _)| profile.id == id);
        found
            .filter(|(profile, _)| !profile.photo.is_empty())
            .map(|(_, bytes)| bytes.clone())
    }

    fn portray(&self, id: &str, photo: Option<(&[u8], &str)>) -> Result<(), String> {
        self.profiled(id, |profile, bytes| {
            let (given, kind) = photo.unwrap_or_default();
            profile.photo = match kind {
                "" => String::new(),
                kind => format!("{}.{kind}", "0".repeat(32)),
            };
            *bytes = given.to_vec();
        });
        Ok(())
    }

    fn set_email(&self, id: &str, email: &str) -> Result<(), String> {
        let email = access::email(email)?;
        self.profiled(id, |profile, _| profile.email = email);
        Ok(())
    }

    fn speak(&self, id: &str, language: &str) -> Result<(), String> {
        self.profiled(id, |profile, _| profile.language = language.to_string());
        Ok(())
    }
}

impl Folk {
    fn profiled(&self, id: &str, change: impl FnOnce(&mut access::Profile, &mut Vec<u8>)) {
        let mut kept = self.1.lock().unwrap();
        if !kept.iter().any(|(profile, _)| profile.id == id) {
            let fresh = access::Profile {
                id: id.to_string(),
                ..access::Profile::default()
            };
            kept.push((fresh, Vec::new()));
        }
        let found = kept
            .iter_mut()
            .find(|(profile, _)| profile.id == id)
            .unwrap();
        change(&mut found.0, &mut found.1);
    }
}

pub const GH_API: &str = r##"#!/bin/sh
echo "gh $*" >> "$DIR/log"
if [ "$1" = "pr" ]; then
  echo '{"url":"https://github.com/acme/shop/pull/7","number":7,"state":"MERGED","additions":3,"deletions":1,"statusCheckRollup":[],"mergeCommit":{"oid":"'$(cat "$DIR/sha")'"}}'
  exit 0
fi
path="$2"
[ "$2" = "--hostname" ] && path="$4"
case "$path" in
  */statuses*) id=${path#*deployments/}; file="$DIR/status-${id%%/*}" ;;
  *sha=*) file="$DIR/deployments" ;;
  *) file="$DIR/any" ;;
esac
[ -f "$file" ] || { echo "gh: Not Found (HTTP 404)" >&2; exit 1; }
cat "$file"
"##;

pub fn stubbed(folder: &Scratch, script: &str) -> Vec<(String, String)> {
    use std::os::unix::fs::PermissionsExt;
    folder.write("bin/gh", script);
    let gh = folder.0.join("bin/gh");
    fs::set_permissions(gh, fs::Permissions::from_mode(0o755)).unwrap();
    let mut given = environment();
    given[0].1 = format!("{}/bin:{}", folder.text(), given[0].1);
    given.push(("DIR".to_string(), folder.text()));
    given
}
