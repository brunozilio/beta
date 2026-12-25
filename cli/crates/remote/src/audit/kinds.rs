#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Authentication,
    UserManagement,
    RoleManagement,
    EntityManagement,
    ApiActivity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Refused,
    Failed,
}

const OTHER: u32 = 99;
const ACTIVITIES: [(Class, u32, &str); 20] = [
    (Class::Authentication, 1, "Logon"),
    (Class::Authentication, 2, "Logoff"),
    (Class::UserManagement, 1, "Create"),
    (Class::UserManagement, 2, "Update"),
    (Class::UserManagement, 3, "Delete"),
    (Class::UserManagement, 4, "Enable"),
    (Class::UserManagement, 5, "Disable"),
    (Class::UserManagement, 12, "Enable MFA Factors"),
    (Class::UserManagement, 13, "Disable MFA Factors"),
    (Class::UserManagement, 16, "Assign Roles"),
    (Class::RoleManagement, 2, "Update"),
    (Class::EntityManagement, 1, "Create"),
    (Class::EntityManagement, 3, "Update"),
    (Class::EntityManagement, 4, "Delete"),
    (Class::EntityManagement, 8, "Enable"),
    (Class::EntityManagement, 9, "Disable"),
    (Class::ApiActivity, 1, "Create"),
    (Class::ApiActivity, 2, "Read"),
    (Class::ApiActivity, 3, "Update"),
    (Class::ApiActivity, 4, "Delete"),
];
const SIGN_INS: [&str; 6] = [
    "enter",
    "enter with a passkey",
    "password",
    "passkey",
    "directory",
    "connect",
];
const PEOPLE: [(&str, u32); 11] = [
    ("access add", 1),
    ("access on", 4),
    ("access off", 5),
    ("access role", 16),
    ("access remove", 6),
    ("passkey added", 12),
    ("passkey removed", 13),
    ("profile name", 2),
    ("profile email", 2),
    ("profile photo", 2),
    ("profile photo remove", 2),
];
const ENTITIES: [(&str, u32); 18] = [
    ("project create", 1),
    ("project change", 3),
    ("project remove", 4),
    ("rule add", 3),
    ("rule remove", 3),
    ("github connect", 8),
    ("github disconnect", 9),
    ("github author", 3),
    ("jira query", 3),
    ("reconnect", 3),
    ("sign in", 3),
    ("setting", 3),
    ("trust", 8),
    ("watch create", 1),
    ("watch address", 3),
    ("watch remove", 4),
    ("sign-in change", 3),
    ("directory token", 3),
];
const VERBS: [(&str, u32); 30] = [
    ("create", 1),
    ("add", 1),
    ("send", 1),
    ("clone", 1),
    ("open", 1),
    ("reply", 1),
    ("react", 1),
    ("request", 1),
    ("look", 2),
    ("test", 2),
    ("change", 3),
    ("move", 3),
    ("brief", 3),
    ("rewind", 3),
    ("switch", 3),
    ("read", 3),
    ("snooze", 3),
    ("merge", 3),
    ("deliver", 3),
    ("accept", 3),
    ("compact", 3),
    ("rewrite", 3),
    ("sync", 3),
    ("edit", 3),
    ("resolve", 3),
    ("reopen", 3),
    ("remove", 4),
    ("clear", 4),
    ("delete", 4),
    ("dismiss", 4),
];
const OWNED: [&str; 2] = ["connector", "provider"];

impl Class {
    pub fn uid(self) -> u32 {
        match self {
            Class::Authentication => 3002,
            Class::UserManagement => 3007,
            Class::RoleManagement => 3008,
            Class::EntityManagement => 3004,
            Class::ApiActivity => 6003,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Class::Authentication => "Authentication",
            Class::UserManagement => "User Management",
            Class::RoleManagement => "Role Management",
            Class::EntityManagement => "Entity Management",
            Class::ApiActivity => "API Activity",
        }
    }

    pub fn category(self) -> (u32, &'static str) {
        match self {
            Class::ApiActivity => (6, "Application Activity"),
            _ => (3, "Identity & Access Management"),
        }
    }

    pub fn event(self) -> String {
        self.name().to_lowercase().replace(' ', "_")
    }

    pub fn activity(self, id: u32) -> &'static str {
        let named = ACTIVITIES
            .iter()
            .find(|(class, uid, _)| *class == self && *uid == id);
        named.map_or("Other", |(_, _, name)| name)
    }
}

pub fn outcome(did: &str) -> (&str, Outcome) {
    if let Some(act) = did.strip_suffix(" refused") {
        return (act, Outcome::Refused);
    }
    if let Some(act) = did.strip_suffix(" failed") {
        return (act, Outcome::Failed);
    }
    let status = directory(did).map_or(0, |(_, _, status)| status);
    match status >= 400 {
        true => (did, Outcome::Failed),
        false => (did, Outcome::Done),
    }
}

pub fn directory(act: &str) -> Option<(&str, &str, u32)> {
    let mut words = act.strip_prefix("directory ")?.split(' ');
    let (method, path) = (words.next()?, words.next()?);
    let status = words.next()?.parse().ok()?;
    Some((method, path, status))
}

fn scim(method: &str, path: &str) -> (Class, u32) {
    match (path.starts_with("/Users"), method) {
        (true, "POST") => (Class::UserManagement, 1),
        (true, "DELETE") => (Class::UserManagement, 3),
        (true, _) => (Class::UserManagement, 2),
        (false, "POST") => (Class::EntityManagement, 1),
        (false, "DELETE") => (Class::EntityManagement, 4),
        (false, _) => (Class::EntityManagement, 3),
    }
}

fn verb(act: &str) -> u32 {
    let words = act.split(' ');
    let mut found = words.filter_map(|word| VERBS.iter().find(|(verb, _)| *verb == word));
    found.next_back().map_or(OTHER, |(_, activity)| *activity)
}

pub fn classify(act: &str, fields: &[(&str, &str)]) -> (Class, u32) {
    let owned = fields.iter().any(|(name, _)| OWNED.contains(name));
    if let Some((method, path, _)) = directory(act) {
        return scim(method, path);
    }
    let listed = |table: &[(&str, u32)]| {
        table
            .iter()
            .find(|(name, _)| *name == act)
            .map(|(_, id)| *id)
    };
    match act {
        "connect" | "disconnect" if owned => (
            Class::EntityManagement,
            if act == "connect" { 8 } else { 9 },
        ),
        "leave" | "leave others" | "disconnect" => (Class::Authentication, 2),
        "permissions change" => (Class::RoleManagement, 2),
        _ if SIGN_INS.contains(&act) => (Class::Authentication, 1),
        _ => match (listed(&PEOPLE), listed(&ENTITIES)) {
            (Some(id), _) => (Class::UserManagement, id),
            (_, Some(id)) => (Class::EntityManagement, id),
            _ => (Class::ApiActivity, verb(act)),
        },
    }
}

#[cfg(test)]
mod tests;
