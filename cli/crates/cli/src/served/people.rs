use access::{Member, People, Profile, Role};
use remote::people;
use std::path::{Path, PathBuf};

pub struct Roll {
    pub home: PathBuf,
}

impl Roll {
    pub fn at(home: &Path) -> Roll {
        Roll {
            home: home.to_path_buf(),
        }
    }

    fn cut(&self, name: &str) {
        let (home, name) = (self.home.clone(), name.to_string());
        std::thread::spawn(move || remote::dismiss(&home, &name));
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
        people::assign(&self.home, name, role)?;
        self.cut(name);
        Ok(())
    }

    fn admit(&self, name: &str, active: bool) -> Result<(), String> {
        people::admit(&self.home, name, active)?;
        if !active {
            self.cut(name);
        }
        Ok(())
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
