use json::Value;

use crate::value::{object, string, text};

pub trait Web: Send + Sync {
    fn open(&self) -> Result<String, String>;

    fn close(&self);

    fn running(&self) -> Option<String>;

    fn updates(&self, _step: &str, sessions: usize) -> String {
        sessions.to_string()
    }
}

pub(super) fn updated(web: &dyn Web, hello: &Value, sessions: usize) -> Value {
    let said = web.updates(text(hello, "step"), sessions);
    object(vec![("type", string("update")), ("said", string(said))])
}

pub(super) fn answered(web: &dyn Web, hello: &Value) -> Value {
    if hello.get("on") != Some(&Value::Bool(true)) {
        web.close();
        return object(vec![("type", string("web")), ("address", string(""))]);
    }
    match web.open() {
        Ok(address) => object(vec![("type", string("web")), ("address", string(address))]),
        Err(problem) => object(vec![("type", string("error")), ("text", string(problem))]),
    }
}
