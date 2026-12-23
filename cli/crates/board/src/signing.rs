use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::hub;
use crate::machine::Programs;
use crate::owners::Owner;
use crate::routes::{Call, Refused, refuse};
use crate::store::{private_folder, write_whole};
use crate::tasks::{path_of, trees_of};
use crate::value::{object, said, string, text};
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use toolbox::worktree::linked;

const WRITTEN: &str = "author.json";
const OWN: &str = "config.worktree";
const APART: &str = "extensions.worktreeConfig";
const LONGEST: usize = 64;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Author {
    pub name: String,
    pub email: String,
}

#[derive(Default)]
pub struct Known(Mutex<Option<Value>>);

impl Known {
    fn kept(&self) -> Option<Value> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.clone()
    }

    pub fn renewed(&self, programs: &Programs) -> Option<Value> {
        let found = hub::user(programs).ok()?;
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *kept = Some(found.clone());
        Some(found)
    }

    fn found(&self, programs: &Programs) -> Option<Value> {
        self.kept().or_else(|| self.renewed(programs))
    }
}

impl Author {
    fn agent() -> Author {
        let named = sys::brand::coauthor().split_once('<');
        Author {
            name: named.map_or("", |(name, _)| name).trim().to_string(),
            email: sys::brand::email(),
        }
    }

    fn of(who: &Value) -> Author {
        let (login, id) = (text(who, "login"), said(who.get("id")));
        let name = text(who, "name");
        Author {
            name: if name.is_empty() { login } else { name }.to_string(),
            email: format!("{id}+{login}@users.noreply.github.com"),
        }
    }

    fn or(self, usual: Author) -> Author {
        let either = |own: String, usual: String| if own.is_empty() { usual } else { own };
        Author {
            name: either(self.name, usual.name),
            email: either(self.email, usual.email),
        }
    }

    fn beyond(self, usual: &Author) -> Author {
        let apart = |own: String, usual: &str| if own == usual { String::new() } else { own };
        Author {
            name: apart(self.name, &usual.name),
            email: apart(self.email, &usual.email),
        }
    }

    pub fn value(&self) -> Value {
        object(vec![
            ("name", string(&self.name)),
            ("email", string(&self.email)),
        ])
    }
}

fn file(home: &Path, owner: &Owner) -> PathBuf {
    hub::folder(home, owner).join(WRITTEN)
}

fn written(home: &Path, owner: &Owner) -> Author {
    let read = fs::read_to_string(file(home, owner)).ok();
    let read = read.and_then(|read| json::parse(&read).ok());
    read.map_or_else(Author::default, |read| Author {
        name: text(&read, "name").to_string(),
        email: text(&read, "email").to_string(),
    })
}

fn write(home: &Path, owner: &Owner, author: &Author) -> Result<(), String> {
    let at = file(home, owner);
    if *author != Author::default() {
        private_folder(&hub::folder(home, owner))?;
        return write_whole(&at, &author.value().to_json());
    }
    match at.exists() {
        true => {
            fs::remove_file(&at).map_err(|error| format!("cannot remove {}: {error}", at.display()))
        }
        false => Ok(()),
    }
}

pub fn own(home: &Path, owner: &Owner) -> Option<Author> {
    let who = hub::who(home, owner)?;
    Some(written(home, owner).or(Author::of(&who)))
}

fn asked(body: &Value) -> Result<Author, Refused> {
    let name = text(body, "name").trim();
    let plain = |each: char| !each.is_control() && !matches!(each, '<' | '>');
    if !name.chars().all(plain) || name.chars().count() > LONGEST {
        let why =
            "write a name of up to 64 characters on one line, without < or >, or leave it empty";
        return Err(refuse(400, why));
    }
    let wrong = "write an email such as ana@example.com, or leave it empty";
    let email = access::email(text(body, "email")).map_err(|_| refuse(400, wrong))?;
    Ok(Author {
        name: name.to_string(),
        email,
    })
}

impl Flow {
    fn of_server(&self) -> Option<Author> {
        let read = |key: &str| {
            let ran = self.programs.run(&["git", "config", key], Path::new("/"));
            let value = ran.out.trim().to_string();
            (ran.ok && !value.is_empty()).then_some(value)
        };
        let git = read("user.name").zip(read("user.email"));
        let git = git.map(|(name, email)| Author { name, email });
        let github = || self.delivery.server.found(&self.programs);
        git.or_else(|| github().as_ref().map(Author::of))
    }

    fn unwritten(&self, owner: Option<&Owner>) -> Author {
        let own = owner
            .filter(|owner| !owner.runs_it)
            .and_then(|owner| hub::who(&self.delivery.home, owner));
        let served = owner.is_none_or(|owner| owner.manages);
        own.as_ref()
            .map(Author::of)
            .or_else(|| served.then(|| self.of_server()).flatten())
            .unwrap_or_else(Author::agent)
    }

    pub(crate) fn author(&self, owner: Option<&Owner>) -> Author {
        let written = owner.map(|owner| written(&self.delivery.home, owner));
        match written {
            Some(whole) if !whole.name.is_empty() && !whole.email.is_empty() => whole,
            some => some.unwrap_or_default().or(self.unwritten(owner)),
        }
    }

    fn signs(&self, tree: &Value) -> bool {
        let path = path_of(tree);
        let Some(found) = linked(&path) else {
            return false;
        };
        if found.admin.join(OWN).is_symlink() {
            return false;
        }
        let local = |key: &str| {
            let asked = ["git", "config", "--local", "--get", key];
            self.programs.run(&asked, &path).out.trim().to_string()
        };
        let ours = hub::managed(&self.delivery.home, text(tree, "repo"));
        if !ours && !local("user.email").is_empty() {
            return false;
        }
        if local(APART) == "true" {
            return true;
        }
        let shared = local("core.worktree").is_empty() && local("core.bare") != "true";
        let asked = ["git", "config", "--local", APART, "true"];
        shared && self.programs.run(&asked, &path).ok
    }

    pub(crate) fn signed(&self, card: &Card) {
        let trees = trees_of(card);
        let signs: Vec<&Value> = trees.iter().filter(|tree| self.signs(tree)).collect();
        if signs.is_empty() {
            return;
        }
        let author = self.author(Owner::of(card).as_ref());
        for tree in signs {
            for (key, value) in [("user.name", &author.name), ("user.email", &author.email)] {
                let line = ["git", "config", "--worktree", key, value];
                self.programs.run(&line, &path_of(tree));
            }
        }
    }
}

impl Board {
    pub(crate) fn authored(&self, call: &Call, owner: &Owner) -> Result<(), Refused> {
        let author = asked(&call.body)?;
        let flow = &self.flow;
        let home = &flow.delivery.home;
        let own = !owner.runs_it && hub::who(home, owner).is_some();
        let server = || owner.manages && flow.delivery.server.found(&flow.programs).is_some();
        if !own && !server() {
            return Err(refuse(400, "connect your GitHub first"));
        }
        write(home, owner, &author.beyond(&flow.unwritten(Some(owner))))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
