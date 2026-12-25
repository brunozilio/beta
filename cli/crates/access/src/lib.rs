use json::Value;
use std::net::IpAddr;
use std::time::Duration;

mod email;
mod pending;

pub use email::email;
pub use pending::Pending;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    See,
    Approve,
    Drive,
    Start,
    End,
    Manage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Viewer,
    Approver,
    Operator,
    Admin,
    Owner,
}

const ROLES: [(&str, Role); 5] = [
    ("owner", Role::Owner),
    ("admin", Role::Admin),
    ("operator", Role::Operator),
    ("approver", Role::Approver),
    ("viewer", Role::Viewer),
];

impl Role {
    pub fn named(name: &str) -> Option<Role> {
        let found = ROLES.iter().find(|(each, _)| *each == name);
        found.map(|(_, role)| *role)
    }

    pub fn name(self) -> &'static str {
        let found = ROLES.iter().find(|(_, role)| *role == self);
        found.map_or("", |(name, _)| name)
    }

    pub fn allows(self, permission: Permission) -> bool {
        match self {
            Role::Owner | Role::Admin => true,
            Role::Operator => permission != Permission::Manage,
            Role::Approver => matches!(permission, Permission::See | Permission::Approve),
            Role::Viewer => permission == Permission::See,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    pub id: String,
    pub name: String,
    pub role: Role,
}

impl Principal {
    pub fn owner() -> Principal {
        Principal {
            id: Role::Owner.name().to_string(),
            name: Role::Owner.name().to_string(),
            role: Role::Owner,
        }
    }

    pub fn may(&self, permission: Permission) -> bool {
        self.role.allows(permission)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Begun {
    pub url: String,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    pub principal: Principal,
    pub lasts: Duration,
}

pub trait SignOn: Send + Sync {
    fn begin(&self, from: Option<IpAddr>) -> Result<Begun, String>;

    fn finish(&self, state: &str, code: &str) -> Result<Admitted, String>;

    fn posted(&self) -> bool {
        false
    }

    fn metadata(&self) -> Option<String> {
        None
    }
}

pub trait Identity: Send + Sync {
    fn identify(&self, credential: &str) -> Option<Principal>;

    fn mark(&self, credential: &str) -> Option<String>;

    fn marked(&self, mark: &str) -> Option<Principal>;

    fn signed(&self, _name: &str, _password: &str) -> Option<String> {
        None
    }

    fn known(&self, _name: &str) -> Option<Principal> {
        None
    }

    fn renew(&self, _name: &str, _password: &str) -> Result<(), String> {
        Err("this server keeps no passwords".to_string())
    }
}

pub trait Ledger: Send + Sync {
    fn read(&self) -> Value;

    fn write(&self, entries: &Value);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passkey {
    pub id: String,
    pub key: Vec<u8>,
    pub name: String,
    pub count: u32,
    pub added: u64,
    pub used: u64,
}

impl Passkey {
    pub fn goes_on(&self, count: u32) -> bool {
        count > self.count || (count == 0 && self.count == 0)
    }
}

pub trait Passkeys: Send + Sync {
    fn handle(&self, person: &str) -> Option<Vec<u8>>;

    fn of(&self, person: &str) -> Vec<Passkey>;

    fn keep(&self, person: &str, passkey: Passkey) -> Result<(), String>;

    fn forget(&self, person: &str, id: &str) -> Result<(), String>;

    fn find(&self, id: &str) -> Option<(String, Passkey)>;

    fn used(&self, id: &str, count: u32, at: u64) -> Result<String, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub role: Role,
    pub active: bool,
    pub password: bool,
    pub passkeys: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub photo: String,
    pub email: String,
    pub language: String,
}

pub trait People: Send + Sync {
    fn all(&self) -> Vec<Member>;

    fn assign(&self, name: &str, role: Role) -> Result<(), String>;

    fn admit(&self, name: &str, active: bool) -> Result<(), String>;

    fn remove(&self, name: &str) -> Result<(), String>;

    fn barred(&self) -> Vec<String> {
        Vec::new()
    }

    fn invite(&self, name: &str, role: Role) -> Result<String, String>;

    fn profiles(&self) -> Vec<Profile>;

    fn seen(&self) -> Vec<(String, u64)> {
        Vec::new()
    }

    fn present(&self, id: &str, name: &str) -> Result<(), String>;

    fn photo(&self, id: &str) -> Option<Vec<u8>>;

    fn portray(&self, id: &str, photo: Option<(&[u8], &str)>) -> Result<(), String>;

    fn set_email(&self, id: &str, email: &str) -> Result<(), String>;

    fn speak(&self, id: &str, language: &str) -> Result<(), String>;

    fn language(&self, id: &str) -> String {
        let found = self.profiles().into_iter().find(|each| each.id == id);
        found.map(|each| each.language).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
