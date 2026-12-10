use crate::project::settings::Layer;
use json::Value;
use sdk::ports::Files;

const TRUSTED: &str = "trusted.json";

pub struct Trusted<'a> {
    pub files: &'a dyn Files,
    pub home: String,
}

impl Trusted<'_> {
    pub fn holds(&self, layer: &Layer) -> bool {
        let entries = self.entries();
        let same = |(folder, digest): &(String, Value)| {
            *folder == layer.folder && digest.as_str() == Some(layer.digest.as_str())
        };
        entries.iter().any(same)
    }

    pub fn knows(&self, folder: &str) -> bool {
        self.entries().iter().any(|(known, _)| known == folder)
    }

    pub fn keep(&self, layer: &Layer) -> Result<(), String> {
        let mut entries = self.entries();
        entries.retain(|(folder, _)| *folder != layer.folder);
        entries.push((layer.folder.clone(), Value::String(layer.digest.clone())));
        let path = self.path();
        self.files
            .write(&path, &Value::Object(entries).to_json())
            .map_err(|error| format!("could not remember the trust in {path}: {error}"))
    }

    fn entries(&self) -> Vec<(String, Value)> {
        let text = self.files.read(&self.path()).unwrap_or_default();
        let value = json::parse(&text).unwrap_or(Value::Null);
        value.as_object().unwrap_or_default().to_vec()
    }

    fn path(&self) -> String {
        format!("{}/{TRUSTED}", self.home.trim_end_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::Trusted;
    use crate::project::settings::Layer;
    use json::Value;
    use sdk::ports::Files;
    use testkit::Memory;

    fn layer(folder: &str, digest: &str) -> Layer {
        Layer {
            folder: folder.to_string(),
            value: Value::Null,
            digest: digest.to_string(),
        }
    }

    #[test]
    fn a_trusted_folder_holds_until_its_digest_changes() {
        let files = Memory::default();
        let trusted = Trusted {
            files: &files,
            home: "/home/me/.beta/".to_string(),
        };
        assert!(!trusted.holds(&layer("/w", "a")) && !trusted.knows("/w"));
        trusted.keep(&layer("/w", "a")).unwrap();
        assert!(trusted.knows("/w"));
        trusted.keep(&layer("/w/api", "b")).unwrap();
        assert!(trusted.holds(&layer("/w", "a")) && trusted.holds(&layer("/w/api", "b")));
        assert!(!trusted.holds(&layer("/w", "changed")));
        trusted.keep(&layer("/w", "changed")).unwrap();
        assert!(trusted.holds(&layer("/w", "changed")) && !trusted.holds(&layer("/w", "a")));
        assert!(
            files
                .read("/home/me/.beta/trusted.json")
                .unwrap()
                .contains("\"/w/api\":\"b\"")
        );
    }

    #[test]
    fn a_broken_trust_file_trusts_nothing() {
        let files = Memory::default();
        files.write("/h/trusted.json", "{oops").unwrap();
        let trusted = Trusted {
            files: &files,
            home: "/h".to_string(),
        };
        assert!(!trusted.holds(&layer("/w", "a")));
    }
}
