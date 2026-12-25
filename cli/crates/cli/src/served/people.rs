use access::{Member, People, Profile, Role};
use remote::people;
use std::path::{Path, PathBuf};
use web::Door;

const SIGNED: &str = "sso:";

pub struct Roll {
    pub home: PathBuf,
    pub door: Door,
}

impl Roll {
    pub fn at(home: &Path, door: Door) -> Roll {
        Roll {
            home: home.to_path_buf(),
            door,
        }
    }
}

fn member(person: people::Person) -> Member {
    Member {
        password: person.enters(),
        passkeys: person.passkeys.len(),
        active: !person.off,
        role: person.role,
        name: person.name,
    }
}

impl People for Roll {
    fn all(&self) -> Vec<Member> {
        people::all(&self.home).into_iter().map(member).collect()
    }

    fn assign(&self, name: &str, role: Role) -> Result<(), String> {
        people::assign(&self.home, name, role)
    }

    fn admit(&self, name: &str, active: bool) -> Result<(), String> {
        match name.starts_with(SIGNED) {
            true => people::barred::admit(&self.home, name, active)?,
            false => people::admit(&self.home, name, active)?,
        }
        if !active {
            self.door.close(name);
        }
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<(), String> {
        match name.starts_with(SIGNED) {
            true => people::profiles::forget(&self.home, name)?,
            false => {
                people::admit(&self.home, name, false)?;
                people::remove(&self.home, name)?;
            }
        }
        self.door.close(name);
        Ok(())
    }

    fn barred(&self) -> Vec<String> {
        people::barred::all(&self.home)
    }

    fn invite(&self, name: &str, role: Role) -> Result<String, String> {
        if role == Role::Owner {
            return Err("choose viewer, approver, operator or admin".to_string());
        }
        people::add(&self.home, name, role)
    }

    fn profiles(&self) -> Vec<Profile> {
        people::profiles::all(&self.home)
    }

    fn seen(&self) -> Vec<(String, u64)> {
        super::ledger::seen(&self.home)
    }

    fn present(&self, id: &str, name: &str) -> Result<(), String> {
        people::profiles::present(&self.home, id, name)
    }

    fn photo(&self, id: &str) -> Option<Vec<u8>> {
        people::profiles::photo(&self.home, id)
    }

    fn portray(&self, id: &str, photo: Option<(&[u8], &str)>) -> Result<(), String> {
        people::profiles::portray(&self.home, id, photo)
    }

    fn set_email(&self, id: &str, email: &str) -> Result<(), String> {
        people::profiles::mail(&self.home, id, email)
    }

    fn speak(&self, id: &str, language: &str) -> Result<(), String> {
        people::profiles::speak(&self.home, id, language)
    }
}

#[cfg(test)]
mod tests;
