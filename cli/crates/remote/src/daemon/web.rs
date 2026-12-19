use json::Value;

use crate::value::{object, string};

pub trait Web: Send + Sync {
    fn open(&self) -> Result<String, String>;

    fn close(&self);

    fn running(&self) -> Option<String>;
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
