use json::Value;

const TIMEOUT_MS: u64 = 60_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub language: String,
    pub program: String,
    pub command: String,
    pub extensions: Vec<String>,
    pub timeout_ms: u64,
}

impl Entry {
    pub fn serves(&self, path: &str) -> bool {
        let lower = path.to_ascii_lowercase();
        self.extensions.iter().any(|end| lower.ends_with(end))
    }
}

pub(crate) fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

fn words(value: &Value, key: &str, language: &str) -> Result<Vec<String>, String> {
    let wrong = || format!("lsp.{language}.{key} must be a list of strings");
    let Some(listed) = value.get(key) else {
        return Ok(Vec::new());
    };
    let listed = listed.as_array().ok_or_else(wrong)?;
    let each = listed.iter().map(|word| word.as_str().map(str::to_string));
    each.collect::<Option<Vec<String>>>().ok_or_else(wrong)
}

fn entry(language: &str, value: &Value) -> Result<Entry, String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    if language.is_empty() || !language.chars().all(plain) {
        return Err(format!(
            "the lsp entry `{language}` needs a name of lower-case letters, digits and _"
        ));
    }
    let command = value.get("command").and_then(Value::as_str).unwrap_or("");
    if command.trim().is_empty() {
        return Err(format!(
            "lsp.{language}.command is missing; name the language server program, such as jdtls"
        ));
    }
    let extensions = words(value, "extensions", language)?;
    if extensions.is_empty() || extensions.iter().any(|end| !end.starts_with('.')) {
        return Err(format!(
            "lsp.{language}.extensions must list the file endings it serves, such as [\".java\"]"
        ));
    }
    let timeout_ms = match value.get("timeout_ms") {
        None => TIMEOUT_MS,
        Some(Value::Number(ms)) if *ms >= 1.0 && ms.fract() == 0.0 => *ms as u64,
        Some(_) => {
            return Err(format!(
                "lsp.{language}.timeout_ms must be a whole number of milliseconds"
            ));
        }
    };
    let line = std::iter::once(command.to_string())
        .chain(words(value, "args", language)?)
        .map(|word| quoted(&word))
        .collect::<Vec<String>>()
        .join(" ");
    Ok(Entry {
        language: language.to_string(),
        program: command.to_string(),
        command: line,
        extensions: extensions
            .iter()
            .map(|end| end.to_ascii_lowercase())
            .collect(),
        timeout_ms,
    })
}

pub fn load(config: &Value) -> Result<Vec<Entry>, String> {
    let listed = match config.get("lsp") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Object(listed)) => listed,
        Some(_) => {
            return Err("the `lsp` setting must map a language to its server; fix it".to_string());
        }
    };
    listed
        .iter()
        .map(|(language, value)| entry(language, value))
        .collect::<Result<Vec<Entry>, String>>()
        .map_err(|error| format!("in the `lsp` setting, {error}"))
}

#[cfg(test)]
mod tests;
