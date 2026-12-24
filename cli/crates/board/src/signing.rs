use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::hub;
use crate::owners::Owner;
use crate::routes::{Call, Refused, refuse};
use crate::store::{private_folder, write_whole};
use crate::tasks::{path_of, trees_of};
use crate::value::{object, said, set, string, text};
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use toolbox::worktree::linked;

mod known;

pub use known::{Account, Known};

const WRITTEN: &str = "author.json";
const OWN: &str = "config.worktree";
const APART: &str = "extensions.worktreeConfig";
const LONGEST: usize = 64;
const TRIES: usize = 3;
const PAUSE: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Author {
    pub name: String,
    pub email: String,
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

fn written(home: &Path, owner: &Owner, account: impl FnOnce() -> Account) -> Author {
    let read = fs::read_to_string(file(home, owner)).ok();
    let read = read.and_then(|read| json::parse(&read).ok());
    let same = |read: &Value| match account() {
        Account::In(who) => said(who.get("id")) == text(read, "account"),
        Account::Out | Account::Unsure => false,
    };
    let read = read.filter(same);
    read.map_or_else(Author::default, |read| Author {
        name: text(&read, "name").to_string(),
        email: text(&read, "email").to_string(),
    })
}

fn write(home: &Path, owner: &Owner, (author, who): (&Author, &Value)) -> Result<(), String> {
    let at = file(home, owner);
    if *author != Author::default() {
        private_folder(&hub::folder(home, owner))?;
        let mut kept = author.value();
        set(&mut kept, "account", string(said(who.get("id"))));
        return write_whole(&at, &kept.to_json());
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
    let usual = Author::of(&who);
    Some(written(home, owner, || Account::In(who)).or(usual))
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
        git.or_else(|| match self.delivery.server.found(&self.programs) {
            Account::In(who) => Some(Author::of(&who)),
            Account::Out | Account::Unsure => None,
        })
    }

    pub(crate) fn own_account(&self, owner: &Owner) -> Option<Value> {
        let who = || hub::who(&self.delivery.home, owner);
        (!owner.runs_it).then(who).flatten()
    }

    fn account(&self, owner: &Owner, server: impl FnOnce() -> Account) -> Account {
        match self.own_account(owner) {
            Some(who) => Account::In(who),
            None if owner.manages => server(),
            None => Account::Out,
        }
    }

    pub(crate) fn account_now(&self, owner: &Owner) -> Account {
        self.account(owner, || self.delivery.server.renewed(&self.programs))
    }

    fn unwritten(&self, owner: Option<&Owner>) -> Author {
        let own = owner.and_then(|owner| self.own_account(owner));
        let served = owner.is_none_or(|owner| owner.manages);
        own.as_ref()
            .map(Author::of)
            .or_else(|| served.then(|| self.of_server()).flatten())
            .unwrap_or_else(Author::agent)
    }

    pub(crate) fn author(&self, owner: Option<&Owner>) -> Author {
        let server = || self.delivery.server.found(&self.programs);
        let written = owner.map(|owner| {
            let account = || self.account(owner, server);
            written(&self.delivery.home, owner, account)
        });
        match written {
            Some(whole) if !whole.name.is_empty() && !whole.email.is_empty() => whole,
            some => some.unwrap_or_default().or(self.unwritten(owner)),
        }
    }

    fn sets(&self, path: &Path, line: &[&str]) -> Result<(), String> {
        let line = [&["git", "config"], line].concat();
        let mut ran = self.programs.run(&line, path);
        for _ in 1..TRIES {
            if ran.ok {
                break;
            }
            thread::sleep(PAUSE);
            ran = self.programs.run(&line, path);
        }
        let why = ran.err.trim();
        let at = path.display();
        ran.ok
            .then_some(())
            .ok_or_else(|| format!("git could not set the author of the commits in {at}: {why}"))
    }

    fn signs(&self, tree: &Value) -> Result<bool, String> {
        let path = path_of(tree);
        let Some(found) = linked(&path) else {
            return Ok(false);
        };
        if found.admin.join(OWN).is_symlink() {
            return Ok(false);
        }
        let local = |key: &str| {
            let asked = ["git", "config", "--local", "--get", key];
            self.programs.run(&asked, &path).out.trim().to_string()
        };
        let ours = hub::managed(&self.delivery.home, text(tree, "repo"));
        if !ours && !local("user.email").is_empty() {
            return Ok(false);
        }
        if local(APART) == "true" {
            return Ok(true);
        }
        if !local("core.worktree").is_empty() || local("core.bare") == "true" {
            return Ok(false);
        }
        self.sets(&path, &["--local", APART, "true"])?;
        Ok(true)
    }

    fn signs_as(&self, path: &Path, author: &Author) -> Result<(), String> {
        let asked = ["git", "config", "--worktree", "--get", "user.name"];
        let before = self.programs.run(&asked, path).out;
        self.sets(path, &["--worktree", "user.name", &author.name])?;
        let email = self.sets(path, &["--worktree", "user.email", &author.email]);
        if email.is_err() {
            let _ = match before.trim() {
                "" => self.sets(path, &["--worktree", "--unset", "user.name"]),
                name => self.sets(path, &["--worktree", "user.name", name]),
            };
        }
        email
    }

    pub(crate) fn signed(&self, card: &Card) -> Result<(), String> {
        let mut signs = Vec::new();
        for tree in trees_of(card) {
            if self.signs(&tree)? {
                signs.push(path_of(&tree));
            }
        }
        if signs.is_empty() {
            return Ok(());
        }
        let author = self.author(Owner::of(card).as_ref());
        signs
            .iter()
            .try_for_each(|path| self.signs_as(path, &author))
    }
}

impl Board {
    pub(crate) fn authored(&self, call: &Call, owner: &Owner) -> Result<Account, Refused> {
        let author = asked(&call.body)?;
        let flow = &self.flow;
        let Account::In(who) = flow.account_now(owner) else {
            return Err(refuse(400, "connect your GitHub first"));
        };
        let author = author.beyond(&flow.unwritten(Some(owner)));
        write(&flow.delivery.home, owner, (&author, &who))?;
        Ok(Account::In(who))
    }
}

#[cfg(test)]
mod tests;
