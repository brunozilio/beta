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
mod tests;
