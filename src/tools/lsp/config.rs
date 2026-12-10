use json::Value;
use sdk::ports::Files;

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

fn quoted(word: &str) -> String {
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

pub fn load(files: &dyn Files, path: &str) -> Result<Vec<Entry>, String> {
    if !files.exists(path) {
        return Ok(Vec::new());
    }
    let config = json::parse(&files.read(path)?)
        .map_err(|error| format!("{path} is not valid JSON ({error}); fix or delete it"))?;
    let listed = match config.get("lsp") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Object(listed)) => listed,
        Some(_) => return Err(format!("{path}: `lsp` must map a language to its server")),
    };
    listed
        .iter()
        .map(|(language, value)| entry(language, value))
        .collect::<Result<Vec<Entry>, String>>()
        .map_err(|error| format!("{path}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::Memory;

    fn loaded(text: &str) -> Result<Vec<Entry>, String> {
        let files = Memory::default();
        files.write("/home/config.json", text).unwrap();
        load(&files, "/home/config.json")
    }

    #[test]
    fn each_language_names_its_server_its_file_endings_and_its_wait() {
        let entries = loaded(
            r#"{"lsp":{"java":{"command":"jdtls","args":["-data","/tmp/it's"],"extensions":[".java"]},
                       "python":{"command":"pyright-langserver","args":["--stdio"],"extensions":[".py",".PYI"],"timeout_ms":5000}}}"#,
        )
        .unwrap();
        assert_eq!(entries[0].command, r"'jdtls' '-data' '/tmp/it'\''s'");
        assert_eq!(entries[0].timeout_ms, 60_000);
        assert_eq!(entries[1].language, "python");
        assert_eq!(entries[1].timeout_ms, 5000);
        assert!(entries[1].serves("src/stubs/A.pyi"));
        assert!(!entries[0].serves("src/A.javax"));
    }

    #[test]
    fn no_file_or_no_lsp_section_means_no_server() {
        assert_eq!(
            load(&Memory::default(), "/home/config.json"),
            Ok(Vec::new())
        );
        assert_eq!(loaded(r#"{"theme":"dark"}"#), Ok(Vec::new()));
    }

    #[test]
    fn a_bad_entry_says_which_field_to_fix() {
        let error = loaded(r#"{"lsp":{"java":{"extensions":[".java"]}}}"#).unwrap_err();
        assert!(error.contains("lsp.java.command is missing"), "{error}");
        let error = loaded(r#"{"lsp":{"java":{"command":"jdtls","extensions":["java"]}}}"#);
        assert!(error.unwrap_err().contains("such as [\".java\"]"));
        let error = loaded(r#"{"lsp":{"Java":{"command":"jdtls","extensions":[".java"]}}}"#);
        assert!(error.unwrap_err().contains("lower-case"));
        let error =
            loaded(r#"{"lsp":{"java":{"command":"jdtls","args":[1],"extensions":[".java"]}}}"#);
        assert!(error.unwrap_err().contains("lsp.java.args"));
        assert!(loaded(r#"{"lsp":[]}"#).is_err());
    }
}
