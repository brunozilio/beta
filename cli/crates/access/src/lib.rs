#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    See,
    Drive,
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Owner,
    Operator,
    Viewer,
}

const ROLES: [(&str, Role); 3] = [
    ("owner", Role::Owner),
    ("operator", Role::Operator),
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
            Role::Owner | Role::Operator => true,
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

pub trait Identity: Send + Sync {
    fn identify(&self, credential: &str) -> Option<Principal>;
}

#[cfg(test)]
mod tests;
