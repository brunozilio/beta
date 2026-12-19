use std::time::Duration;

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
    fn begin(&self) -> Result<Begun, String>;

    fn finish(&self, state: &str, code: &str) -> Result<Admitted, String>;
}

pub trait Identity: Send + Sync {
    fn identify(&self, credential: &str) -> Option<Principal>;

    fn signed(&self, _name: &str, _password: &str) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests;
