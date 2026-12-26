use crate::value::{figure, holds, number, object, string, text, texts};
use json::Value;
use local::capture::Shot;
use local::sandbox::Posture;

const LONGEST: usize = 4_096;
pub const DRAFT: &str = "draft";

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
    pub posture: Posture,
    pub offline: bool,
    pub shot: Option<Shot>,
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

fn posture(value: &Value) -> Posture {
    match (holds(value, DRAFT), holds(value, "frozen")) {
        (true, _) => Posture::Draft,
        (false, true) => Posture::Frozen,
        (false, false) => Posture::Open,
    }
}

fn shot(value: &Value) -> Shot {
    let side = |name: &str| u32::try_from(number(value, name)).unwrap_or(0);
    Shot {
        port: u16::try_from(number(value, "port")).unwrap_or(0),
        path: text(value, "path"),
        width: side("width"),
        height: side("height"),
    }
}

fn shown(shot: &Shot) -> Value {
    object(vec![
        ("port", figure(shot.port.into())),
        ("path", string(&shot.path)),
        ("width", figure(shot.width.into())),
        ("height", figure(shot.height.into())),
    ])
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
            posture: posture(value),
            offline: holds(value, "offline"),
            shot: value.get("shot").map(shot),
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
        let shown = self
            .shot
            .as_ref()
            .is_none_or(|shot| self.posture == Posture::Draft && shot.checked().is_ok());
        let known = shown && plain(&self.task) && image && owned(&self.user) && folders;
        match known && entered(&self.folder) && self.env.iter().all(named) {
            true => Ok(()),
            false => Err("the server asked for a command this worker does not run".to_string()),
        }
    }

    pub fn value(&self) -> Value {
        let env = self.env.iter();
        let env = env.map(|(name, value)| (name.clone(), string(value)));
        let folders = self.folders.iter().map(|each| string(each));
        let mut told = vec![
            ("task", string(&self.task)),
            ("image", string(&self.image)),
            ("user", string(&self.user)),
            ("folders", Value::Array(folders.collect())),
            ("folder", string(&self.folder)),
            ("script", string(&self.script)),
            ("command", string(&self.command)),
            ("env", Value::Object(env.collect())),
            ("frozen", Value::Bool(self.posture != Posture::Open)),
            (DRAFT, Value::Bool(self.posture == Posture::Draft)),
            ("offline", Value::Bool(self.offline)),
        ];
        told.extend(self.shot.as_ref().map(|shot| ("shot", shown(shot))));
        object(told)
    }
}

#[cfg(test)]
pub(crate) mod tests;
