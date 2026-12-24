use crate::value::{holds, object, string, text, texts};
use json::Value;

const LONGEST: usize = 4_096;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spec {
    pub task: String,
    pub image: String,
    pub user: String,
    pub folders: Vec<String>,
    pub folder: String,
    pub script: String,
    pub command: String,
    pub env: Vec<(String, String)>,
    pub frozen: bool,
    pub offline: bool,
}

pub fn plain(name: &str) -> bool {
    let simple = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
    !name.is_empty() && name.len() <= 80 && name.bytes().all(simple) && !name.starts_with('-')
}

fn entered(path: &str) -> bool {
    let mut parts = path.split('/').skip(1);
    let clean = parts.all(|part| !matches!(part, "" | "." | ".."));
    let odd = |each: char| each.is_control() || each == ',' || each == ':';
    path.starts_with('/') && path.len() <= LONGEST && clean && !path.contains(odd)
}

fn owned(user: &str) -> bool {
    let number = |each: &str| each.parse::<u32>().is_ok();
    user.split_once(':')
        .is_some_and(|(uid, gid)| number(uid) && number(gid))
}

fn variables(value: &Value) -> Vec<(String, String)> {
    let list = value.get("env").and_then(Value::as_object);
    let each = list.unwrap_or_default().iter();
    each.filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string())))
        .collect()
}

impl Spec {
    pub fn read(value: &Value) -> Result<Spec, String> {
        let spec = Spec {
            task: text(value, "task"),
            image: text(value, "image"),
            user: text(value, "user"),
            folders: texts(value, "folders"),
            folder: text(value, "folder"),
            script: text(value, "script"),
            command: text(value, "command"),
            env: variables(value),
            frozen: holds(value, "frozen"),
            offline: holds(value, "offline"),
        };
        spec.checked().map(|()| spec)
    }

    fn checked(&self) -> Result<(), String> {
        let image = !self.image.is_empty()
            && !self.image.starts_with('-')
            && !self
                .image
                .contains(|each: char| each.is_whitespace() || each.is_control());
        let named = |(name, _): &(String, String)| {
            !name.is_empty() && !name.starts_with('-') && !name.contains(['=', '\0'])
        };
        let folders = !self.folders.is_empty() && self.folders.iter().all(|each| entered(each));
        let known = plain(&self.task) && image && owned(&self.user) && folders;
        match known && entered(&self.folder) && self.env.iter().all(named) {
            true => Ok(()),
            false => Err("the server asked for a command this worker does not run".to_string()),
        }
    }

    pub fn value(&self) -> Value {
        let env = self.env.iter();
        let env = env.map(|(name, value)| (name.clone(), string(value)));
        let folders = self.folders.iter().map(|each| string(each));
        object(vec![
            ("task", string(&self.task)),
            ("image", string(&self.image)),
            ("user", string(&self.user)),
            ("folders", Value::Array(folders.collect())),
            ("folder", string(&self.folder)),
            ("script", string(&self.script)),
            ("command", string(&self.command)),
            ("env", Value::Object(env.collect())),
            ("frozen", Value::Bool(self.frozen)),
            ("offline", Value::Bool(self.offline)),
        ])
    }
}

#[cfg(test)]
pub(crate) mod tests;
