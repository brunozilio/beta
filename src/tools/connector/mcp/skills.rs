use super::rpc::{object, string, text};
use super::{Conn, SKILLS};
use json::Value;

const ENTRY: &str = "SKILL.md";
const FOLDER: &str = "inode/directory";
const MOST_FILES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFile {
    pub uri: String,
    pub digest: String,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub uri: String,
    pub name: String,
    pub description: String,
    pub files: Option<Vec<SkillFile>>,
}

impl Skill {
    pub fn root(&self) -> &str {
        self.uri
            .strip_suffix(ENTRY)
            .unwrap_or(&self.uri)
            .trim_end_matches('/')
    }

    pub fn file(&self, relative: &str) -> Result<String, String> {
        let plain = |part: &str| !part.is_empty() && part != "." && part != "..";
        let safe = !relative.contains("://") && relative.split('/').all(plain);
        if !safe {
            return Err(format!(
                "`{relative}` is not a file of the skill {}; give a path inside it, such as references/checklist.md",
                self.name
            ));
        }
        Ok(format!("{}/{relative}", self.root()))
    }

    pub fn listed(&self, uri: &str) -> Option<&SkillFile> {
        let files = self.files.as_deref().unwrap_or_default();
        files.iter().find(|file| file.uri == uri)
    }
}

fn file(value: &Value) -> SkillFile {
    SkillFile {
        uri: text(value, "uri").to_string(),
        digest: text(value, "digest").to_string(),
        size: value
            .get("size")
            .and_then(Value::as_f64)
            .map(|size| size as u64),
    }
}

fn skill(value: &Value) -> Skill {
    let front = value.get("frontmatter").unwrap_or(&Value::Null);
    let files = value.get("resources").and_then(Value::as_array);
    Skill {
        uri: text(value, "uri").to_string(),
        name: text(front, "name").to_string(),
        description: text(front, "description").to_string(),
        files: files.map(|all| all.iter().map(file).collect()),
    }
}

pub fn verified(expected: &SkillFile, bytes: &[u8]) -> Result<(), String> {
    let size_matches = expected.size.is_none_or(|size| size == bytes.len() as u64);
    let digest = format!("sha256:{}", encoding::sha256::sha256_hex(bytes));
    let digest_matches = expected.digest.is_empty() || expected.digest == digest;
    match size_matches && digest_matches {
        true => Ok(()),
        false => Err(format!(
            "{} is not the file the server listed (size or digest differ); it was not used",
            expected.uri
        )),
    }
}

impl Conn<'_> {
    pub fn skills(&mut self) -> Result<Vec<Skill>, String> {
        if !self.offers(SKILLS) {
            return Ok(Vec::new());
        }
        let found = self.listed("skills/list", "skills", &object(Vec::new()))?;
        Ok(found
            .iter()
            .map(skill)
            .filter(|each| !each.name.is_empty())
            .collect())
    }

    pub fn read_resource(&mut self, uri: &str) -> Result<Vec<u8>, String> {
        let found = self.request("resources/read", object(vec![("uri", string(uri))]))?;
        let contents = found.get("contents").and_then(Value::as_array);
        let first = contents.unwrap_or_default().first();
        let first = first.ok_or_else(|| format!("the server sent nothing for {uri}"))?;
        if let Some(text) = first.get("text").and_then(Value::as_str) {
            return Ok(text.as_bytes().to_vec());
        }
        let blob = first.get("blob").and_then(Value::as_str).unwrap_or("");
        encoding::base64::decode(blob).map_err(|_| format!("the server sent {uri} unreadable"))
    }

    pub fn reads_folders(&self) -> bool {
        self.extension(SKILLS).get("directoryRead") == Some(&Value::Bool(true))
    }

    pub fn folder(&mut self, uri: &str) -> Result<Vec<String>, String> {
        let mut found = Vec::new();
        let mut waiting = vec![uri.to_string()];
        while let Some(next) = waiting.pop() {
            let params = object(vec![("uri", string(&next))]);
            for entry in self.listed("resources/directory/read", "resources", &params)? {
                let at = text(&entry, "uri").to_string();
                match text(&entry, "mimeType") == FOLDER {
                    true => waiting.push(at),
                    false => found.push(at),
                }
                if found.len() + waiting.len() > MOST_FILES {
                    return Ok(found);
                }
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::DISCOVERED;
    use super::*;
    use testkit::ScriptedHttp;

    const LISTED: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"complete","skills":[{"uri":"skill://code-review/SKILL.md","frontmatter":{"name":"code-review","description":"Review code."},"resources":[{"uri":"skill://code-review/SKILL.md","digest":"sha256:DIGEST","size":5}]},{"uri":"skill://open/SKILL.md","frontmatter":{"name":"open","description":"Any."},"resources":"dynamic"}]}}"#;

    fn server(answers: &[&str]) -> ScriptedHttp {
        let http = ScriptedHttp::default();
        let offered = DISCOVERED.replace(
            r#""io.modelcontextprotocol/tasks":{}"#,
            r#""io.modelcontextprotocol/skills":{"directoryRead":true}"#,
        );
        http.says(200, &offered, &[]);
        for body in answers {
            http.says(200, body, &[]);
        }
        http
    }

    #[test]
    fn skills_are_listed_with_their_files_or_as_dynamic() {
        let http = server(&[LISTED]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        assert!(conn.reads_folders());
        let skills = conn.skills().unwrap();
        assert_eq!(skills[0].name, "code-review");
        assert_eq!(skills[0].root(), "skill://code-review");
        assert_eq!(skills[0].files.as_ref().unwrap()[0].size, Some(5));
        assert!(skills[0].listed("skill://code-review/SKILL.md").is_some());
        assert_eq!(skills[1].files, None);
        assert!(
            http.calls.lock().unwrap()[1]
                .2
                .contains(r#""method":"skills/list""#)
        );
    }

    #[test]
    fn a_file_is_used_only_when_its_size_and_digest_match_the_listing() {
        let listed = SkillFile {
            uri: "skill://a/SKILL.md".to_string(),
            digest: format!("sha256:{}", encoding::sha256::sha256_hex(b"hello")),
            size: Some(5),
        };
        assert!(verified(&listed, b"hello").is_ok());
        assert!(
            verified(&listed, b"hellO")
                .unwrap_err()
                .contains("not the file")
        );
        let unsized_file = SkillFile {
            size: None,
            digest: String::new(),
            ..listed
        };
        assert!(verified(&unsized_file, b"anything").is_ok());
    }

    #[test]
    fn a_relative_path_stays_inside_the_skill() {
        let http = server(&[LISTED]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let skill = conn.skills().unwrap().remove(0);
        assert_eq!(
            skill.file("references/checklist.md").unwrap(),
            "skill://code-review/references/checklist.md"
        );
        for bad in [
            "../other/SKILL.md",
            "/etc/passwd",
            "a//b",
            "https://evil.test/x",
        ] {
            assert!(skill.file(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_resource_is_read_as_text_or_from_base64_and_a_folder_is_walked() {
        let http = server(&[
            r##"{"jsonrpc":"2.0","id":2,"result":{"contents":[{"uri":"skill://a/SKILL.md","text":"# A"}]}}"##,
            r#"{"jsonrpc":"2.0","id":3,"result":{"contents":[{"uri":"skill://a/x.bin","blob":"aGk="}]}}"#,
            r#"{"jsonrpc":"2.0","id":4,"result":{"resources":[{"uri":"skill://a/SKILL.md"},{"uri":"skill://a/refs","mimeType":"inode/directory"}]}}"#,
            r#"{"jsonrpc":"2.0","id":5,"result":{"resources":[{"uri":"skill://a/refs/one.md"}]}}"#,
        ]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        assert_eq!(conn.read_resource("skill://a/SKILL.md").unwrap(), b"# A");
        assert_eq!(conn.read_resource("skill://a/x.bin").unwrap(), b"hi");
        assert_eq!(
            conn.folder("skill://a").unwrap(),
            ["skill://a/SKILL.md", "skill://a/refs/one.md"]
        );
        let calls = http.calls.lock().unwrap();
        assert!(
            calls[1]
                .1
                .contains(&("Mcp-Name".into(), "skill://a/SKILL.md".into()))
        );
    }
}
