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
        let mut all = self.held()?;
        all.retain(|(key, _)| key != name);
        if let Some(value) = value {
            all.push((name.to_string(), value.clone()));
        }
        self.files
            .write_private(&self.path(), &Value::Object(all).to_json())
    }
}

#[cfg(test)]
mod tests {
    use super::JsonVault;
    use sdk::ports::{Files, Vault};
    use testkit::Memory;

    #[test]
    fn secrets_are_kept_by_name_in_grants_json_under_the_home_folder() {
        let files = Memory::default();
        let vault = JsonVault {
            files: &files,
            home: "/home".to_string(),
        };
        assert_eq!(vault.get("docs"), Ok(None));
        let secret = json::parse(r#"{"access":"a"}"#).unwrap();
        vault.put("docs", Some(&secret)).unwrap();
        vault.put("wiki", Some(&secret)).unwrap();
        assert_eq!(vault.get("docs"), Ok(Some(secret.clone())));
        assert!(
            files
                .read("/home/grants.json")
                .unwrap()
                .contains("\"wiki\"")
        );
        vault.put("docs", None).unwrap();
        assert_eq!(vault.get("docs"), Ok(None));
        assert_eq!(vault.get("wiki"), Ok(Some(secret)));
    }

    #[test]
    fn a_broken_grants_file_says_to_delete_it_and_sign_in_again() {
        let files = Memory::default();
        files.write("/home/grants.json", "{").unwrap();
        let vault = JsonVault {
            files: &files,
            home: "/home".to_string(),
        };
        assert!(vault.get("docs").unwrap_err().contains("sign in again"));
    }
}
