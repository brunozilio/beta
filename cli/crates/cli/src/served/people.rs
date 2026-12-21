use access::{Member, People, Role};
use remote::people;
use std::path::PathBuf;

pub struct Roll {
    pub home: PathBuf,
}

impl Roll {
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
}

#[cfg(test)]
mod tests;
