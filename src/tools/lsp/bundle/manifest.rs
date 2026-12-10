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
mod tests {
    use super::parse;

    const SHA: &str = "3621cbc4649c676873676bfde8bcf07bf3ed08da19e04bd98ab8aff5debdf6fd";

    fn manifest(archive: &str) -> String {
        format!(
            "server = \"ty\"\nversion = \"1.3.0\"\nlicense = \"MIT\"\n\n[[archive]]\n{archive}\n"
        )
    }

    #[test]
    fn a_manifest_names_the_server_its_version_license_and_one_archive_per_platform() {
        let text = manifest(&format!(
            "platform = \"darwin-arm64\"\nurl = \"https://x.test/ty.tar.gz\"\nsha256 = \"{SHA}\"\nprogram = \"ty-aarch64-apple-darwin/ty\""
        ));
        let parsed = parse(&text).unwrap();
        assert_eq!(
            (parsed.server.as_str(), parsed.version.as_str()),
            ("ty", "1.3.0")
        );
        assert_eq!(parsed.license, "MIT");
        let archive = parsed.archive("darwin-arm64").unwrap();
        assert_eq!(archive.program, "ty-aarch64-apple-darwin/ty");
        assert_eq!(parsed.archive("linux-x64"), None);
    }

    #[test]
    fn an_archive_for_any_platform_fits_every_one() {
        let text = manifest(&format!(
            "platform = \"any\"\nurl = \"https://x.test/j.tar.gz\"\nsha256 = \"{SHA}\""
        ));
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.archive("linux-arm64").unwrap().program, "");
    }

    #[test]
    fn a_broken_manifest_says_what_to_fix() {
        let short = manifest("platform = \"any\"\nurl = \"u\"\nsha256 = \"abc\"");
        assert!(parse(&short).unwrap_err().contains("64 lower-case hex"));
        let upper = manifest(&format!(
            "platform = \"any\"\nurl = \"u\"\nsha256 = \"{}\"",
            SHA.to_uppercase()
        ));
        assert!(parse(&upper).is_err());
        let escape = manifest(&format!(
            "platform = \"any\"\nurl = \"u\"\nsha256 = \"{SHA}\"\nprogram = \"../../bin/sh\""
        ));
        assert!(parse(&escape).unwrap_err().contains("path inside it"));
        let none = "server = \"ty\"\nversion = \"1\"\nlicense = \"MIT\"\n";
        assert!(parse(none).unwrap_err().contains("no [[archive]]"));
        assert!(parse("version = \"1\"").unwrap_err().contains("`server`"));
    }

    #[test]
    fn every_vendored_manifest_parses_and_covers_the_four_platforms() {
        for bundle in super::super::all() {
            let parsed = parse(bundle.manifest).unwrap();
            for platform in ["darwin-arm64", "darwin-x64", "linux-x64", "linux-arm64"] {
                assert!(
                    parsed.archive(platform).is_some(),
                    "{} {platform}",
                    parsed.server
                );
            }
        }
    }
}
