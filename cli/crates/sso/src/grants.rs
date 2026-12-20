use access::{Admitted, Principal, Role};
use json::Value;
use std::time::Duration;

const HOURS: f64 = 8.0;
const MOST_HOURS: f64 = 24.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grants {
    pub roles: Vec<(String, Role)>,
    pub everyone: Option<Role>,
    pub lasts: Duration,
}

fn role(name: &str) -> Result<Role, String> {
    Role::named(name).filter(|role| *role != Role::Owner).ok_or_else(|| {
        format!("{name} is not a role to give with server.sso; use admin, operator, approver or viewer")
    })
}

impl Grants {
    pub fn read(given: &Value) -> Result<Grants, String> {
        let roles = given.get("roles").and_then(Value::as_object);
        let roles = roles.unwrap_or_default().iter().map(|(group, name)| {
            let name = name.as_str().unwrap_or_default();
            role(name).map(|role| (group.clone(), role))
        });
        let hours = given.get("hours").and_then(Value::as_f64).unwrap_or(HOURS);
        if !(hours > 0.0 && hours <= MOST_HOURS) {
            return Err(format!("server.sso.hours must be up to {MOST_HOURS}"));
        }
        let everyone = given.get("everyone").and_then(Value::as_str).map(str::trim);
        let everyone = everyone.filter(|name| !name.is_empty()).map(role);
        let grants = Grants {
            roles: roles.collect::<Result<_, String>>()?,
            everyone: everyone.transpose()?,
            lasts: Duration::from_secs_f64(hours * 3600.0),
        };
        if grants.roles.is_empty() && grants.everyone.is_none() {
            return Err(
                "server.sso lets nobody in: give roles to groups in server.sso.roles, or one to whoever signs in with server.sso.everyone"
                    .to_string(),
            );
        }
        Ok(grants)
    }

    pub fn role(&self, groups: &[String]) -> Option<Role> {
        let theirs = self
            .roles
            .iter()
            .filter(|(group, _)| groups.contains(group));
        let given = theirs.map(|(_, role)| *role).chain(self.everyone);
        given.max()
    }

    pub fn admitted(
        &self,
        person: &str,
        name: String,
        groups: &[String],
    ) -> Result<Admitted, String> {
        let role = self.role(groups).ok_or_else(|| {
            format!("{name} signed in, but no group of theirs has access; ask who runs this server")
        })?;
        let id = format!("sso:{person}");
        Ok(Admitted {
            principal: Principal { id, name, role },
            lasts: self.lasts,
        })
    }
}
