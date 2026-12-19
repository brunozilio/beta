use access::Role;
use json::Value;
use std::time::Duration;

const HOURS: f64 = 8.0;
const MOST_HOURS: f64 = 24.0;
const SCOPES: &str = "openid profile email";
const GROUPS: &str = "groups";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub issuer: String,
    pub client: String,
    pub secret: String,
    pub scopes: String,
    pub groups: String,
    pub roles: Vec<(String, Role)>,
    pub everyone: Option<Role>,
    pub lasts: Duration,
}

fn role(name: &str) -> Result<Role, String> {
    Role::named(name).filter(|role| *role != Role::Owner).ok_or_else(|| {
        format!("{name} is not a role to give with server.sso; use admin, operator, approver or viewer")
    })
}

pub fn safe(address: &str) -> bool {
    let local = ["http://127.0.0.1:", "http://localhost:"];
    address.starts_with("https://") || local.iter().any(|start| address.starts_with(start))
}

impl Settings {
    pub fn read(given: &Value, secret: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let text = |name: &str| {
            let found = given.get(name).and_then(Value::as_str).map(str::trim);
            found.filter(|text| !text.is_empty()).map(str::to_string)
        };
        let needed = |name: &str| text(name).ok_or(format!("server.sso.{name} is missing"));
        let issuer = needed("issuer")?.trim_end_matches('/').to_string();
        if !safe(&issuer) {
            return Err("server.sso.issuer must be an https:// address".to_string());
        }
        let secret = match text("secret") {
            Some(name) => secret(&name).ok_or(format!(
                "server.sso.secret names the variable {name}, which is not set"
            ))?,
            None => String::new(),
        };
        let roles = given.get("roles").and_then(Value::as_object);
        let roles = roles.unwrap_or_default().iter().map(|(group, name)| {
            let name = name.as_str().unwrap_or_default();
            role(name).map(|role| (group.clone(), role))
        });
        let hours = given.get("hours").and_then(Value::as_f64).unwrap_or(HOURS);
        if !(hours > 0.0 && hours <= MOST_HOURS) {
            return Err(format!("server.sso.hours must be up to {MOST_HOURS}"));
        }
        let settings = Settings {
            issuer,
            client: needed("client")?,
            secret,
            scopes: text("scopes").unwrap_or_else(|| SCOPES.to_string()),
            groups: text("groups").unwrap_or_else(|| GROUPS.to_string()),
            roles: roles.collect::<Result<_, String>>()?,
            everyone: text("everyone").map(|name| role(&name)).transpose()?,
            lasts: Duration::from_secs_f64(hours * 3600.0),
        };
        if settings.roles.is_empty() && settings.everyone.is_none() {
            return Err(
                "server.sso lets nobody in: give roles to groups in server.sso.roles, or one to whoever signs in with server.sso.everyone"
                    .to_string(),
            );
        }
        Ok(settings)
    }

    pub fn role(&self, groups: &[String]) -> Option<Role> {
        let theirs = self
            .roles
            .iter()
            .filter(|(group, _)| groups.contains(group));
        let given = theirs.map(|(_, role)| *role).chain(self.everyone);
        given.max()
    }
}

#[cfg(test)]
mod tests;
