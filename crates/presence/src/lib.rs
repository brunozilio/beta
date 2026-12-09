use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use json::Value;

const BEAT: Duration = Duration::from_secs(10);
const STALE_SECONDS: u64 = 45;
const ANSWER: &str = ".answer";
const INBOX: &str = ".inbox";
const FEED: &str = ".feed";
const MAX_RESULT: usize = 12_000;
const MAX_TEXT: usize = 600;
const MAX_REPLY: usize = 4000;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Asked {
    pub id: u64,
    pub title: String,
    pub body: Vec<String>,
    pub choices: Vec<String>,
    pub hints: Vec<String>,
    pub free: bool,
    pub multi: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Picks(Vec<usize>),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Prompt(String),
    Interrupt,
    Mode(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Session {
    pub id: String,
    pub cwd: String,
    pub title: String,
    pub console: String,
    pub busy: bool,
    pub prompt: String,
    pub reply: String,
    pub asked: Option<Asked>,
    pub turn: u64,
    pub model: String,
    pub mode: String,
    pub context: u64,
    pub beat: u64,
}

pub struct Presence {
    root: PathBuf,
    session: Session,
    written: Instant,
    next: u64,
    feed: Option<File>,
    pending: VecDeque<Command>,
}

impl Presence {
    pub fn open(root: &Path, cwd: &str, console: &str) -> Presence {
        let mut live = Presence {
            root: root.to_path_buf(),
            session: Session {
                id: std::process::id().to_string(),
                cwd: cwd.to_string(),
                console: console.to_string(),
                ..Session::default()
            },
            written: Instant::now(),
            next: 1,
            feed: None,
            pending: VecDeque::new(),
        };
        live.write();
        let _ = fs::remove_file(live.file(FEED));
        live.feed = OpenOptions::new()
            .create(true)
            .append(true)
            .open(live.file(FEED))
            .ok();
        live
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn begin(&mut self, prompt: &str, title: Option<&str>) {
        self.session.busy = true;
        self.session.prompt = cut(prompt, MAX_TEXT);
        self.session.title = title.unwrap_or_default().to_string();
        self.write();
    }

    pub fn end(&mut self, reply: &str, title: Option<&str>) {
        self.session.busy = false;
        self.session.turn += 1;
        self.session.reply = cut(reply, MAX_REPLY);
        self.session.title = title.unwrap_or_default().to_string();
        self.write();
    }

    pub fn ask(&mut self, mut asked: Asked) -> u64 {
        asked.id = self.next;
        self.next += 1;
        let _ = fs::remove_file(self.answer_path());
        self.session.asked = Some(asked);
        self.write();
        self.next - 1
    }

    pub fn answer(&mut self) -> Option<Answer> {
        let asked = self.session.asked.as_ref()?;
        let text = fs::read_to_string(self.answer_path()).ok()?;
        let _ = fs::remove_file(self.answer_path());
        let value = json::parse(&text).ok()?;
        match number(&value, "asked") == asked.id {
            true => read_answer(&value).filter(|answer| fits(asked, answer)),
            false => None,
        }
    }

    pub fn command(&mut self) -> Option<Command> {
        if self.pending.is_empty() {
            self.take_inbox();
        }
        self.pending.pop_front()
    }

    pub fn feed(&mut self, event: Value) {
        if let Some(file) = self.feed.as_mut() {
            let _ = writeln!(file, "{}", event.to_json());
        }
    }

    pub fn status(&mut self, model: &str, mode: &str, context: u64) {
        let changed = self.session.model != model
            || self.session.mode != mode
            || self.session.context != context;
        self.session.model = model.to_string();
        self.session.mode = mode.to_string();
        self.session.context = context;
        if changed {
            self.write();
        }
    }

    fn take_inbox(&mut self) {
        let taking = self.root.join(format!(".{}{INBOX}", self.session.id));
        if fs::rename(self.file(INBOX), &taking).is_err() {
            return;
        }
        let text = fs::read_to_string(&taking).unwrap_or_default();
        let _ = fs::remove_file(&taking);
        let commands = text
            .lines()
            .filter_map(|line| json::parse(line).ok())
            .filter_map(|value| command_from(&value));
        self.pending.extend(commands);
    }

    pub fn settle(&mut self) {
        if self.session.asked.take().is_some() {
            let _ = fs::remove_file(self.answer_path());
            self.write();
        }
    }

    pub fn beat(&mut self) {
        if self.written.elapsed() >= BEAT {
            self.write();
        }
    }

    fn write(&mut self) {
        self.written = Instant::now();
        self.session.beat = now();
        let _ = fs::create_dir_all(&self.root);
        let path = self.root.join(format!("{}.json", self.session.id));
        let temp = self.root.join(format!(".{}.json", self.session.id));
        let written = fs::write(&temp, to_value(&self.session).to_json());
        if written.is_ok() {
            let _ = fs::rename(&temp, &path);
        }
    }

    fn answer_path(&self) -> PathBuf {
        self.file(ANSWER)
    }

    fn file(&self, suffix: &str) -> PathBuf {
        self.root.join(format!("{}{suffix}", self.session.id))
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.root.join(format!("{}.json", self.session.id)));
        let _ = fs::remove_file(self.answer_path());
        let _ = fs::remove_file(self.file(INBOX));
        let _ = fs::remove_file(self.file(FEED));
    }
}

pub fn send(root: &Path, id: &str, command: &Command) -> Result<Session, String> {
    let session = find(root, id)?;
    let line = format!("{}\n", command_value(command).to_json());
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join(format!("{id}{INBOX}")))
        .and_then(|mut file| file.write_all(line.as_bytes()))
        .map_err(|e| format!("cannot pass the command to session {id}: {e}"))?;
    Ok(session)
}

pub fn feed_path(root: &Path, id: &str) -> PathBuf {
    root.join(format!("{id}{FEED}"))
}

pub fn clip(text: &str) -> String {
    cut(text, MAX_RESULT)
}

pub fn command_value(command: &Command) -> Value {
    let (key, value) = match command {
        Command::Prompt(text) => ("prompt", Value::String(text.trim().to_string())),
        Command::Interrupt => ("interrupt", Value::Bool(true)),
        Command::Mode(mode) => ("mode", Value::String(mode.clone())),
    };
    Value::Object(vec![(key.to_string(), value)])
}

pub fn command_from(value: &Value) -> Option<Command> {
    if let Some(text) = value.get("prompt").and_then(Value::as_str) {
        return (!text.trim().is_empty()).then(|| Command::Prompt(text.to_string()));
    }
    if let Some(mode) = value.get("mode").and_then(Value::as_str) {
        return Some(Command::Mode(mode.to_string()));
    }
    matches!(value.get("interrupt"), Some(Value::Bool(true))).then_some(Command::Interrupt)
}

pub fn find(root: &Path, id: &str) -> Result<Session, String> {
    sessions(root)
        .into_iter()
        .find(|session| session.id == id)
        .ok_or_else(|| format!("no live session {id}; list the sessions again"))
}

pub fn sessions(root: &Path) -> Vec<Session> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found: Vec<Session> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_state(path))
        .filter_map(|path| read_session(&path))
        .collect();
    found.sort_by_key(|session| std::cmp::Reverse(session.beat));
    found
}

pub fn reply(root: &Path, id: &str, asked: u64, answer: &Answer) -> Result<(), String> {
    let open = find(root, id)?
        .asked
        .filter(|open| open.id == asked)
        .ok_or("that question was already answered; list the sessions again")?;
    if !fits(&open, answer) {
        return Err("pick one of the listed choices".to_string());
    }
    let mut fields = vec![("asked".to_string(), Value::Number(asked as f64))];
    fields.push(match answer {
        Answer::Picks(picks) => (
            "picks".to_string(),
            Value::Array(picks.iter().map(|p| Value::Number(*p as f64)).collect()),
        ),
        Answer::Text(text) => ("text".to_string(), Value::String(text.clone())),
    });
    let temp = root.join(format!(".{id}{ANSWER}"));
    fs::write(&temp, Value::Object(fields).to_json())
        .and_then(|()| fs::rename(&temp, root.join(format!("{id}{ANSWER}"))))
        .map_err(|e| format!("cannot pass the answer to session {id}: {e}"))
}

pub fn read_answer(value: &Value) -> Option<Answer> {
    if let Some(text) = value.get("text").and_then(Value::as_str) {
        return Some(Answer::Text(text.to_string()));
    }
    let picks = value.get("picks")?.as_array()?;
    let picks: Option<Vec<usize>> = picks
        .iter()
        .map(|pick| pick.as_f64().filter(|n| *n >= 0.0).map(|n| n as usize))
        .collect();
    picks.filter(|picks| !picks.is_empty()).map(Answer::Picks)
}

fn fits(asked: &Asked, answer: &Answer) -> bool {
    match answer {
        Answer::Text(text) => asked.free && !text.trim().is_empty(),
        Answer::Picks(picks) => {
            (asked.multi || picks.len() == 1) && picks.iter().all(|p| *p < asked.choices.len())
        }
    }
}

fn is_state(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.ends_with(".json") && !name.starts_with('.')
}

fn read_session(path: &Path) -> Option<Session> {
    let session = from_value(&json::parse(&fs::read_to_string(path).ok()?).ok()?);
    if now().saturating_sub(session.beat) > STALE_SECONDS {
        let _ = fs::remove_file(path);
        return None;
    }
    Some(session)
}

pub fn to_value(session: &Session) -> Value {
    let text = |s: &str| Value::String(s.to_string());
    Value::Object(vec![
        ("id".into(), text(&session.id)),
        ("cwd".into(), text(&session.cwd)),
        ("title".into(), text(&session.title)),
        ("console".into(), text(&session.console)),
        ("busy".into(), Value::Bool(session.busy)),
        ("prompt".into(), text(&session.prompt)),
        ("reply".into(), text(&session.reply)),
        (
            "asked".into(),
            session.asked.as_ref().map_or(Value::Null, asked_value),
        ),
        ("turn".into(), Value::Number(session.turn as f64)),
        ("model".into(), text(&session.model)),
        ("mode".into(), text(&session.mode)),
        ("context".into(), Value::Number(session.context as f64)),
        ("beat".into(), Value::Number(session.beat as f64)),
    ])
}

fn asked_value(asked: &Asked) -> Value {
    let list = |items: &[String]| Value::Array(items.iter().cloned().map(Value::String).collect());
    Value::Object(vec![
        ("id".into(), Value::Number(asked.id as f64)),
        ("title".into(), Value::String(asked.title.clone())),
        ("body".into(), list(&asked.body)),
        ("choices".into(), list(&asked.choices)),
        ("hints".into(), list(&asked.hints)),
        ("free".into(), Value::Bool(asked.free)),
        ("multi".into(), Value::Bool(asked.multi)),
    ])
}

pub fn from_value(value: &Value) -> Session {
    Session {
        id: text(value, "id"),
        cwd: text(value, "cwd"),
        title: text(value, "title"),
        console: text(value, "console"),
        busy: flag(value, "busy"),
        prompt: text(value, "prompt"),
        reply: text(value, "reply"),
        asked: value
            .get("asked")
            .filter(|asked| asked.as_object().is_some())
            .map(asked_from),
        turn: number(value, "turn"),
        model: text(value, "model"),
        mode: text(value, "mode"),
        context: number(value, "context"),
        beat: number(value, "beat"),
    }
}

fn asked_from(value: &Value) -> Asked {
    Asked {
        id: number(value, "id"),
        title: text(value, "title"),
        body: texts(value, "body"),
        choices: texts(value, "choices"),
        hints: texts(value, "hints"),
        free: flag(value, "free"),
        multi: flag(value, "multi"),
    }
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn texts(value: &Value, key: &str) -> Vec<String> {
    let items = value.get(key).and_then(Value::as_array).unwrap_or(&[]);
    items
        .iter()
        .filter_map(|item| item.as_str().map(str::to_string))
        .collect()
}

fn flag(value: &Value, key: &str) -> bool {
    matches!(value.get(key), Some(Value::Bool(true)))
}

fn number(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0) as u64
}

fn cut(text: &str, max: usize) -> String {
    let text = text.trim();
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("presence-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn question() -> Asked {
        Asked {
            title: "Allow this tool call?".to_string(),
            body: vec!["bash ls".to_string()],
            choices: vec!["Yes".to_string(), "No".to_string()],
            ..Asked::default()
        }
    }

    #[test]
    fn a_session_is_listed_while_open_and_gone_when_dropped() {
        let root = root("listed");
        let mut live = Presence::open(&root, "/work", "c1");
        live.begin("fix the bug", Some("Bug fix"));
        let listed = sessions(&root);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].console, "c1");
        assert!(listed[0].busy);
        assert_eq!(listed[0].title, "Bug fix");
        live.end("Fixed.", Some("Bug fix"));
        assert_eq!(sessions(&root)[0].reply, "Fixed.");
        drop(live);
        assert!(sessions(&root).is_empty());
    }

    #[test]
    fn a_reply_reaches_the_open_question_once() {
        let root = root("reply");
        let mut live = Presence::open(&root, "/work", "");
        let id = live.ask(question());
        let pid = live.session().id.clone();
        assert!(reply(&root, &pid, id + 1, &Answer::Picks(vec![0])).is_err());
        assert!(reply(&root, &pid, id, &Answer::Picks(vec![5])).is_err());
        assert!(reply(&root, &pid, id, &Answer::Text("maybe".into())).is_err());
        reply(&root, &pid, id, &Answer::Picks(vec![1])).unwrap();
        assert_eq!(live.answer(), Some(Answer::Picks(vec![1])));
        assert_eq!(live.answer(), None);
        live.settle();
        assert_eq!(sessions(&root)[0].asked, None);
        assert!(reply(&root, &pid, id, &Answer::Picks(vec![0])).is_err());
    }

    #[test]
    fn an_answer_for_an_older_question_is_ignored() {
        let root = root("older");
        let mut live = Presence::open(&root, "/work", "");
        let first = live.ask(question());
        reply(
            &root,
            &live.session().id.clone(),
            first,
            &Answer::Picks(vec![0]),
        )
        .unwrap();
        live.settle();
        let second = live.ask(Asked {
            free: true,
            ..question()
        });
        assert_ne!(first, second);
        assert_eq!(live.answer(), None);
        let pid = live.session().id.clone();
        reply(&root, &pid, second, &Answer::Text("use main".into())).unwrap();
        assert_eq!(live.answer(), Some(Answer::Text("use main".into())));
    }

    #[test]
    fn commands_wait_in_the_inbox_in_order() {
        let root = root("inbox");
        let mut live = Presence::open(&root, "/work", "c1");
        let pid = live.session().id.clone();
        let prompt = Command::Prompt("list files".into());
        assert!(send(&root, "nobody", &prompt).is_err());
        assert_eq!(send(&root, &pid, &prompt).unwrap().turn, 0);
        send(&root, &pid, &Command::Interrupt).unwrap();
        send(&root, &pid, &Command::Mode("plan".into())).unwrap();
        assert_eq!(live.command(), Some(prompt));
        assert_eq!(live.command(), Some(Command::Interrupt));
        assert_eq!(live.command(), Some(Command::Mode("plan".into())));
        assert_eq!(live.command(), None);
        live.begin("list files", None);
        live.end("Two files.", None);
        assert_eq!(sessions(&root)[0].turn, 1);
        send(&root, &pid, &Command::Interrupt).unwrap();
        drop(live);
        assert!(!root.join(format!("{pid}{INBOX}")).exists());
    }

    #[test]
    fn the_feed_keeps_every_event_until_the_session_ends() {
        let root = root("feed");
        let mut live = Presence::open(&root, "/work", "");
        let pid = live.session().id.clone();
        live.feed(Value::Object(vec![(
            "type".into(),
            Value::String("user".into()),
        )]));
        live.feed(Value::Object(vec![(
            "type".into(),
            Value::String("end".into()),
        )]));
        let text = fs::read_to_string(feed_path(&root, &pid)).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.starts_with(r#"{"type":"user"}"#));
        live.status("qwen", "plan", 12);
        assert_eq!(sessions(&root)[0].mode, "plan");
        drop(live);
        assert!(!feed_path(&root, &pid).exists());
    }

    #[test]
    fn stale_sessions_are_dropped_from_the_list() {
        let root = root("stale");
        fs::create_dir_all(&root).unwrap();
        let old = Session {
            id: "1".into(),
            beat: 5,
            ..Session::default()
        };
        fs::write(root.join("1.json"), to_value(&old).to_json()).unwrap();
        assert!(sessions(&root).is_empty());
        assert!(!root.join("1.json").exists());
    }

    #[test]
    fn a_session_survives_the_json_round_trip() {
        let session = Session {
            id: "7".into(),
            busy: true,
            asked: Some(Asked {
                id: 3,
                multi: true,
                ..question()
            }),
            beat: 9,
            ..Session::default()
        };
        assert_eq!(from_value(&to_value(&session)), session);
    }

    #[test]
    fn long_text_is_cut() {
        assert_eq!(
            cut(&"é".repeat(MAX_TEXT + 5), MAX_TEXT).chars().count(),
            MAX_TEXT + 1
        );
    }
}
