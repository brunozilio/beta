use json::Value;
use sdk::ports::{Files, Vault};

const GRANTS: &str = "grants.json";

pub struct JsonVault<'a> {
    pub files: &'a dyn Files,
    pub home: String,
}

impl JsonVault<'_> {
    fn path(&self) -> String {
        format!("{}/{GRANTS}", self.home)
    }

    fn held(&self) -> Result<Vec<(String, Value)>, String> {
        let path = self.path();
        if !self.files.exists(&path) {
            return Ok(Vec::new());
        }
        let parsed = json::parse(&self.files.read(&path)?).map_err(|error| {
            format!("{path} is not valid JSON ({error}); delete it and sign in again")
        })?;
        Ok(parsed.as_object().unwrap_or_default().to_vec())
    }
}

impl Vault for JsonVault<'_> {
    fn get(&self, name: &str) -> Result<Option<Value>, String> {
        let all = self.held()?;
        let found = all.into_iter().find(|(key, _)| key == name);
        Ok(found.map(|(_, value)| value))
    }

    fn put(&self, name: &str, value: Option<&Value>) -> Result<(), String> {
        let path = self.path();
        super::lock::locked(self.files, &path, || {
            let mut all = self.held()?;
            all.retain(|(key, _)| key != name);
            if let Some(value) = value {
                all.push((name.to_string(), value.clone()));
            }
            self.files
                .write_private(&path, &Value::Object(all).to_json())
        })
    }
}

#[cfg(test)]
mod tests;
