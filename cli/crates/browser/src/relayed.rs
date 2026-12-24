use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

use json::Value;

use crate::files;
use crate::home::Home;
use crate::host;
use crate::session::{CONNECT_WAIT, Session};
use crate::tools::session_key;
use crate::value::{is_true, list, set, text};

const UPLOAD_LIMIT: u64 = 5 * 1024 * 1024;

pub trait Elsewhere: Send + Sync {
    fn instead(&self) -> bool {
        false
    }

    fn apart(&self) -> Option<String> {
        None
    }

    fn call(
        &self,
        name: &str,
        input: &Value,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Value, String>;
}

static FALLBACK: OnceLock<Arc<dyn Elsewhere>> = OnceLock::new();

pub fn fall_back(to: Arc<dyn Elsewhere>) {
    let _ = FALLBACK.set(to);
}

pub fn offered() -> bool {
    fallback().is_some()
}

pub(crate) fn fallback() -> Option<&'static Arc<dyn Elsewhere>> {
    FALLBACK.get()
}

fn prepared(root: &Path, name: &str, input: &Value) -> Result<Value, String> {
    match name {
        "file_upload" => files::attach(input, root, UPLOAD_LIMIT),
        "browser_batch" => {
            let mut actions = list(input, "actions").to_vec();
            let mut encoded = 0;
            for action in &mut actions {
                if text(action, "name") != "file_upload" {
                    continue;
                }
                let given = action.get("input").unwrap_or(&Value::Null);
                let attached = files::attach(given, root, UPLOAD_LIMIT)?;
                let files = list(&attached, "files").iter();
                encoded += files.map(|file| text(file, "data").len()).sum::<usize>();
                if encoded as u64 > UPLOAD_LIMIT.div_ceil(3) * 4 {
                    return Err("The files of this batch add up to more than 5 MB; upload them in separate calls.".to_string());
                }
                set(action, "input", attached);
            }
            let mut input = input.clone();
            if !actions.is_empty() {
                set(&mut input, "actions", Value::Array(actions));
            }
            Ok(input)
        }
        _ => Ok(input.clone()),
    }
}

pub(crate) fn sent(
    far: &dyn Elsewhere,
    root: &Path,
    (name, input): (&str, &Value),
    cancelled: &dyn Fn() -> bool,
) -> Result<Value, String> {
    let given = prepared(root, name, input)?;
    let answer = far.call(name, &given, cancelled)?;
    Ok(settled(root, (name, input), answer))
}

fn keeps(name: &str, input: &Value) -> bool {
    match name {
        "computer" => is_true(input, "save_to_disk"),
        "browser_batch" => list(input, "actions").iter().any(|action| {
            let given = action.get("input").unwrap_or(&Value::Null);
            text(action, "name") == "computer" && is_true(given, "save_to_disk")
        }),
        _ => false,
    }
}

fn settled(root: &Path, (name, input): (&str, &Value), answer: Value) -> Value {
    match keeps(name, input) {
        true => files::save_images(answer, root),
        false => answer,
    }
}

pub fn run(
    home: &Home,
    (name, input): (&str, &Value),
    cancel: &AtomicBool,
) -> Result<Value, String> {
    let session = Session {
        key: session_key(),
        link: host::host(home)?,
        root: Path::new("/"),
        ask: None,
        cancel,
        connect_wait: CONNECT_WAIT,
        relayed: true,
    };
    Ok(session.call(name, input))
}

#[cfg(test)]
mod tests;
