use json::Value;

pub const SCOPES: [&str; 6] = ["see", "work", "approve", "accounts", "browser", "manage"];
pub const WORKER: &str = "worker";
pub const STAYS: &str = "offline_access";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub id: String,
    pub client: String,
    pub name: String,
    pub scopes: Vec<String>,
    pub squad: Option<String>,
    pub renews: bool,
}

fn text(value: &Value, name: &str) -> Option<String> {
    Some(value.get(name)?.as_str()?.to_string())
}

pub fn scoped(given: &str) -> Vec<String> {
    let known = SCOPES
        .into_iter()
        .chain([WORKER])
        .filter(|scope| given.split(' ').any(|each| each == *scope));
    known.map(str::to_string).collect()
}

impl Link {
    pub fn calls(&self) -> bool {
        self.scopes
            .iter()
            .any(|scope| SCOPES.contains(&scope.as_str()))
    }

    pub fn works(&self) -> bool {
        self.scopes.iter().any(|scope| scope == WORKER)
    }

    pub fn read(value: &Value) -> Option<Link> {
        Some(Link {
            id: text(value, "id")?,
            client: text(value, "client")?,
            name: text(value, "name")?,
            scopes: scoped(&text(value, "scopes")?),
            squad: text(value, "squad"),
            renews: value.get("renews") == Some(&Value::Bool(true)),
        })
    }

    pub fn value(&self) -> Value {
        let text = |text: &str| Value::String(text.to_string());
        let mut fields = vec![
            ("id", text(&self.id)),
            ("client", text(&self.client)),
            ("name", text(&self.name)),
            ("scopes", text(&self.scopes.join(" "))),
            ("renews", Value::Bool(self.renews)),
        ];
        fields.extend(self.squad.as_deref().map(|squad| ("squad", text(squad))));
        crate::site::object(fields)
    }
}

#[cfg(test)]
mod tests;
