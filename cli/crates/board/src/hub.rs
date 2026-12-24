use crate::machine::{Programs, spawned};
use crate::owners::Owner;
use crate::store::{Listeners, private_folder, write_whole};
use crate::value::{figure, object, string, text};
use json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

mod lent;
mod repos;

pub use lent::{author, environment, server};
pub use repos::{clone, holds_in, listed, managed, shelf};

const FOLDER: &str = "gh";
const WHO: &str = "who.json";
const SIGN_IN: [&str; 11] = [
    "gh",
    "auth",
    "login",
    "--hostname",
    "github.com",
    "--git-protocol",
    "https",
    "--web",
    "--insecure-storage",
    "--scopes",
    "repo,read:org",
];
const WAIT: Duration = Duration::from_secs(15);
const PAUSE: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Asked {
    number: u64,
    pid: u32,
    url: String,
    code: String,
    problem: String,
    over: bool,
}

#[derive(Default)]
pub struct Hub {
    asked: Mutex<(u64, HashMap<String, Asked>)>,
    listeners: Listeners,
}

pub fn folder(home: &Path, owner: &Owner) -> PathBuf {
    owner.folder(home).join(FOLDER)
}

pub fn who(home: &Path, owner: &Owner) -> Option<Value> {
    let read = fs::read_to_string(folder(home, owner).join(WHO)).ok()?;
    json::parse(&read).ok()
}

pub fn code_in(line: &str) -> Option<String> {
    let mut words = line.split(|each: char| !(each.is_ascii_alphanumeric() || each == '-'));
    let part = |part: &str| {
        let plain = |each: u8| each.is_ascii_uppercase() || each.is_ascii_digit();
        part.len() == 4 && part.bytes().all(plain)
    };
    let code = |word: &&str| {
        let halves = word.split_once('-');
        halves.is_some_and(|(first, second)| part(first) && part(second))
    };
    words.find(code).map(str::to_string)
}

pub fn url_in(line: &str) -> Option<String> {
    let mut words = line.split_whitespace();
    let url = words.find(|word| word.starts_with("https://github.com/"));
    url.map(str::to_string)
}

fn learned(programs: &Programs, at: &Path) -> Result<(), String> {
    let asked = ["gh", "api", "user"];
    let ran = programs.run(&asked, Path::new("/"));
    let user = json::parse(&ran.out).ok().filter(|_| ran.ok);
    let user = user.ok_or_else(|| format!("GitHub did not say who signed in: {}", ran.err))?;
    let (login, name) = (text(&user, "login"), text(&user, "name"));
    let id = user.get("id").and_then(Value::as_f64).unwrap_or(0.0) as u64;
    let who = object(vec![
        ("login", string(login)),
        ("name", string(if name.is_empty() { login } else { name })),
        ("id", figure(id)),
    ]);
    write_whole(&at.join(WHO), &who.to_json())
}

fn refusal(said: &[String]) -> String {
    if said.iter().any(|line| line.starts_with("unknown flag")) {
        return "the gh on the server is too old to sign in here; update gh there and connect again"
            .to_string();
    }
    let last = said.iter().rev().find(|line| !line.trim().is_empty());
    last.map_or_else(
        || "gh ended the sign-in without saying why; connect again".to_string(),
        |line| line.trim().to_string(),
    )
}

impl Hub {
    pub fn new(listeners: Listeners) -> Hub {
        Hub {
            asked: Mutex::default(),
            listeners,
        }
    }

    fn asked(&self) -> MutexGuard<'_, (u64, HashMap<String, Asked>)> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, (id, number): (&str, u64), work: impl FnOnce(&mut Asked)) {
        let mut asked = self.asked();
        let found = asked.1.get_mut(id).filter(|each| each.number == number);
        if let Some(found) = found {
            work(found);
        }
    }

    pub fn pending(&self, owner: &Owner) -> Value {
        let asked = self.asked();
        let Some(found) = asked.1.get(&owner.id) else {
            return Value::Null;
        };
        object(vec![
            ("url", string(&found.url)),
            ("code", string(&found.code)),
            ("problem", string(&found.problem)),
        ])
    }

    pub fn cancel(&self, programs: &Programs, owner: &Owner) {
        let former = self.asked().1.remove(&owner.id);
        if let Some(former) = former.filter(|each| !each.over && each.pid != 0) {
            let line = ["kill", "-TERM", &former.pid.to_string()];
            programs.run(&line, Path::new("/"));
        }
    }

    pub fn forget(&self, programs: &Programs, home: &Path, owner: &Owner) -> Result<(), String> {
        self.cancel(programs, owner);
        let at = folder(home, owner);
        match at.exists() {
            true => fs::remove_dir_all(&at)
                .map_err(|error| format!("cannot remove {}: {error}", at.display())),
            false => Ok(()),
        }
    }

    pub fn sign_in(
        self: &Arc<Self>,
        programs: &Programs,
        home: &Path,
        owner: &Owner,
    ) -> Result<(), String> {
        self.cancel(programs, owner);
        if !programs.finds("gh") {
            return Err("install gh on the server to connect GitHub".to_string());
        }
        let draft = folder(home, owner).with_extension("new");
        let _ = fs::remove_dir_all(&draft);
        private_folder(&draft)?;
        let mut command = programs.command(SIGN_IN[0]);
        command
            .args(&SIGN_IN[1..])
            .envs(lent::signing(&draft))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let child = spawned(&mut command);
        let mut child = child.map_err(|error| format!("cannot run gh: {error}"))?;
        let number = {
            let mut asked = self.asked();
            asked.0 += 1;
            let fresh = Asked {
                number: asked.0,
                pid: child.id(),
                ..Asked::default()
            };
            let number = fresh.number;
            asked.1.insert(owner.id.clone(), fresh);
            number
        };
        let (hub, own) = (Arc::clone(self), (owner.clone(), home.to_path_buf()));
        let programs = programs.clone();
        thread::spawn(move || {
            let (owner, home) = own;
            let live = (owner.id.as_str(), number);
            let mut said = Vec::new();
            if let Some(stderr) = child.stderr.take() {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    hub.heard(live, &line);
                    said.push(line);
                }
            }
            let ok = child.wait().is_ok_and(|status| status.success());
            let done = match ok {
                true => kept(&programs, &draft, &folder(&home, &owner)),
                false => Err(refusal(&said)),
            };
            hub.ended(live, done);
        });
        self.shown(&owner.id);
        Ok(())
    }

    fn heard(&self, live: (&str, u64), line: &str) {
        self.change(live, |asked| {
            asked.code = code_in(line).unwrap_or_else(|| asked.code.clone());
            asked.url = url_in(line).unwrap_or_else(|| asked.url.clone());
        });
    }

    fn ended(&self, live: (&str, u64), done: Result<(), String>) {
        match done {
            Ok(()) => {
                let mut asked = self.asked();
                if asked
                    .1
                    .get(live.0)
                    .is_some_and(|each| each.number == live.1)
                {
                    asked.1.remove(live.0);
                }
            }
            Err(why) => self.change(live, |asked| {
                asked.over = true;
                asked.problem = why;
            }),
        }
        let told = vec![("only", string(live.0)), ("github", Value::Bool(true))];
        self.listeners.tell(object(told));
    }

    fn shown(&self, id: &str) {
        let start = Instant::now();
        while start.elapsed() < WAIT {
            let ready = self.asked().1.get(id).is_none_or(|asked| {
                let shown = !asked.url.is_empty() && !asked.code.is_empty();
                shown || asked.over
            });
            if ready {
                return;
            }
            thread::sleep(PAUSE);
        }
    }
}

fn kept(programs: &Programs, draft: &Path, at: &Path) -> Result<(), String> {
    learned(&programs.with(lent::signing(draft)), draft)?;
    let _ = fs::remove_dir_all(at);
    fs::rename(draft, at).map_err(|error| format!("cannot keep the sign-in: {error}"))
}

#[cfg(test)]
mod tests;
