use json::Value;

const ANY: &str = "any";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive {
    pub platform: String,
    pub url: String,
    pub sha256: String,
    pub program: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub server: String,
    pub version: String,
    pub license: String,
    pub archives: Vec<Archive>,
}

impl Manifest {
    pub fn archive(&self, platform: &str) -> Option<&Archive> {
        let fits = |each: &&Archive| each.platform == platform || each.platform == ANY;
        self.archives.iter().find(fits)
    }
}

fn field(value: &Value, key: &str, at: &str) -> Result<String, String> {
    let found = value.get(key).and_then(Value::as_str);
    let found = found.filter(|text| !text.trim().is_empty());
    found
        .map(str::to_string)
        .ok_or_else(|| format!("{at} needs `{key}` as text between quotes"))
}

fn plain(word: &str) -> bool {
    let fine = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    !word.is_empty() && word.chars().all(fine) && !word.starts_with('.')
}

fn relative(path: &str) -> bool {
    path.is_empty() || path.split('/').all(plain)
}

fn archive(value: &Value, at: &str) -> Result<Archive, String> {
    let platform = field(value, "platform", at)?;
    let sha256 = field(value, "sha256", at)?;
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    if sha256.len() != 64 || !sha256.chars().all(hex) {
        return Err(format!(
            "{at}: the sha256 of {platform} must be 64 lower-case hex digits"
        ));
    }
    let program = value.get("program").and_then(Value::as_str).unwrap_or("");
    if !plain(&platform) || !relative(program) {
        return Err(format!(
            "{at}: the platform and the program of an archive must be plain names and a path inside it, such as package/lib/tsc"
        ));
    }
    Ok(Archive {
        platform,
        url: field(value, "url", at)?,
        sha256,
        program: program.to_string(),
    })
}

pub fn parse(text: &str) -> Result<Manifest, String> {
    let value = toml::parse(text)
        .map_err(|error| format!("a vendored manifest is not valid TOML ({error}); fix it"))?;
    let server = field(&value, "server", "a vendored manifest")?;
    if !plain(&server) {
        return Err(format!(
            "the server name `{server}` must be letters, digits, ., - or _"
        ));
    }
    let at = format!("vendor/lsp/{server}/manifest.toml");
    let version = field(&value, "version", &at)?;
    if !plain(&version) {
        return Err(format!(
            "{at}: the version must be letters, digits, ., - or _"
        ));
    }
    let listed = value.get("archive").and_then(Value::as_array);
    let archives = listed.unwrap_or_default().iter();
    let archives = archives
        .map(|each| archive(each, &at))
        .collect::<Result<Vec<Archive>, String>>()?;
    if archives.is_empty() {
        return Err(format!("{at} lists no [[archive]]; add one per platform"));
    }
    Ok(Manifest {
        license: field(&value, "license", &at)?,
        server,
        version,
        archives,
    })
}

#[cfg(test)]
mod tests;
