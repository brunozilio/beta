use crate::{USER, object, schemas, string};
use json::Value;

const LONGEST: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: String,
    pub outside: String,
    pub name: String,
    pub shown: String,
    pub active: bool,
}

fn text(value: &Value, name: &str) -> String {
    let found = value.get(name).and_then(Value::as_str);
    found.unwrap_or_default().trim().to_string()
}

fn truth(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) if text.eq_ignore_ascii_case("true") => Some(true),
        Value::String(text) if text.eq_ignore_ascii_case("false") => Some(false),
        _ => None,
    }
}

impl User {
    pub fn read(id: String, body: &Value) -> Result<User, String> {
        let name = text(body, "userName");
        if name.is_empty() || name.len() > LONGEST {
            return Err(format!("userName must be 1 to {LONGEST} characters"));
        }
        let active = match body.get("active") {
            None | Some(Value::Null) => true,
            Some(given) => truth(given).ok_or("active must be true or false")?,
        };
        Ok(User {
            id,
            outside: text(body, "externalId"),
            name,
            shown: text(body, "displayName"),
            active,
        })
    }

    pub fn value(&self) -> Value {
        let kept = [("externalId", &self.outside), ("displayName", &self.shown)];
        let mut fields = vec![
            schemas(USER),
            ("id", string(&self.id)),
            ("userName", string(&self.name)),
            ("active", Value::Bool(self.active)),
            (
                "meta",
                object(vec![
                    ("resourceType", string("User")),
                    ("location", string(&format!("/scim/v2/Users/{}", self.id))),
                ]),
            ),
        ];
        let given = kept.into_iter().filter(|(_, value)| !value.is_empty());
        fields.extend(given.map(|(name, value)| (name, string(value))));
        object(fields)
    }

    fn set(&mut self, name: &str, value: &Value) -> Result<(), String> {
        let said = value.as_str().unwrap_or_default().trim().to_string();
        match name.to_ascii_lowercase().as_str() {
            "active" => self.active = truth(value).ok_or("active must be true or false")?,
            "username" if !said.is_empty() && said.len() <= LONGEST => self.name = said,
            "username" => return Err("userName cannot be empty".to_string()),
            "externalid" => self.outside = said,
            "displayname" => self.shown = said,
            _ => {}
        }
        Ok(())
    }

    pub fn patched(mut self, body: &Value) -> Result<User, String> {
        let given = body.get("Operations").and_then(Value::as_array);
        for operation in given.ok_or("a PATCH carries Operations")? {
            let kind = text(operation, "op").to_ascii_lowercase();
            if kind != "replace" && kind != "add" {
                continue;
            }
            let value = operation.get("value").unwrap_or(&Value::Null);
            let path = text(operation, "path");
            match value.as_object().filter(|_| path.is_empty()) {
                Some(fields) => {
                    for (name, value) in fields {
                        self.set(name, value)?;
                    }
                }
                None => self.set(&path, value)?,
            }
        }
        Ok(self)
    }
}
