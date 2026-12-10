use json::Value;
use sdk::ports::{Environment, Vault};

pub type Values = Vec<(String, String)>;

pub struct Kept<'a> {
    pub env: &'a dyn Environment,
    pub values: Values,
}

impl Environment for Kept<'_> {
    fn var(&self, name: &str) -> Option<String> {
        let found = self.values.iter().find(|(key, _)| key == name);
        let found = found.map(|(_, value)| value.clone());
        found.or_else(|| self.env.var(name))
    }
}

pub fn of(vault: &dyn Vault, name: &str) -> Result<Values, String> {
    let held = vault.get(name)?;
    let pairs = held.as_ref().and_then(Value::as_object).unwrap_or_default();
    let text = |(key, value): &(String, Value)| Some((key.clone(), value.as_str()?.to_string()));
    Ok(pairs.iter().filter_map(text).collect())
}

pub fn keep(vault: &dyn Vault, name: &str, values: &[(String, String)]) -> Result<(), String> {
    let text = |(key, value): &(String, String)| (key.clone(), Value::String(value.clone()));
    let written = Value::Object(values.iter().map(text).collect());
    vault.put(name, Some(&written))
}

#[cfg(test)]
mod tests {
    use super::{Kept, keep, of};
    use sdk::ports::Environment;
    use testkit::{Memory, Shelf};

    #[test]
    fn kept_values_are_read_back_by_connector_and_come_before_the_environment() {
        let vault = Shelf::default();
        assert_eq!(of(&vault, "jira"), Ok(Vec::new()));
        let values = vec![("JIRA_TOKEN".to_string(), "typed".to_string())];
        keep(&vault, "jira", &values).unwrap();
        assert_eq!(of(&vault, "jira"), Ok(values.clone()));
        let env = Memory::default();
        env.set_var("JIRA_TOKEN", "set");
        env.set_var("JIRA_USER", "ana");
        let kept = Kept { env: &env, values };
        assert_eq!(kept.var("JIRA_TOKEN").as_deref(), Some("typed"));
        assert_eq!(kept.var("JIRA_USER").as_deref(), Some("ana"));
        assert_eq!(kept.var("NOPE"), None);
    }
}
