pub const MAX_OUTPUT_TOKENS: &str = "max_output_tokens";
pub const TOKEN_VARIABLE: &str = "token_variable";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting {
    pub key: &'static str,
    pub default: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    values: Vec<(String, String)>,
}

impl Settings {
    pub fn from_defaults(schema: &[Setting]) -> Self {
        let values = schema
            .iter()
            .map(|setting| (setting.key.to_string(), setting.default.to_string()))
            .collect();
        Settings { values }
    }

    pub fn with(mut self, key: &str, value: &str) -> Self {
        match self.values.iter_mut().find(|(known, _)| known == key) {
            Some(found) => found.1 = value.to_string(),
            None => self.values.push((key.to_string(), value.to_string())),
        }
        self
    }

    pub fn get(&self, key: &str) -> &str {
        self.values
            .iter()
            .find(|(known, _)| known == key)
            .map_or("", |(_, value)| value.as_str())
    }

    pub fn pairs(&self) -> &[(String, String)] {
        &self.values
    }

    pub fn words(&self, key: &str) -> Vec<String> {
        self.get(key)
            .split_whitespace()
            .map(str::to_string)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Platform {
    pub os: String,
    pub arch: String,
}

#[cfg(test)]
mod tests {
    use super::{Setting, Settings};

    const SCHEMA: [Setting; 2] = [
        Setting {
            key: "api",
            default: "https://api.example.com",
        },
        Setting {
            key: "models",
            default: "a b  c",
        },
    ];

    #[test]
    fn defaults_apply_and_overrides_win() {
        let settings = Settings::from_defaults(&SCHEMA).with("api", "http://local");
        assert_eq!(settings.get("api"), "http://local");
        assert_eq!(settings.get("missing"), "");
    }

    #[test]
    fn words_split_on_any_whitespace() {
        let settings = Settings::from_defaults(&SCHEMA);
        assert_eq!(settings.words("models"), vec!["a", "b", "c"]);
    }
}
