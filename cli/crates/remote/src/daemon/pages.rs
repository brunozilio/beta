use json::Value;

use super::router::environment;
use crate::value::{object, string, text};

pub struct Page<'a> {
    pub plugin: &'a str,
    pub workspace: &'a str,
    pub environment: Vec<(String, String)>,
}

pub trait Pages: Send + Sync {
    fn open(&self, page: &Page) -> Result<String, String>;

    fn close(&self, plugin: &str) -> Result<bool, String>;

    fn close_all(&self);

    fn running(&self) -> Vec<String>;
}

fn opened(pages: &dyn Pages, hello: &Value) -> Result<String, String> {
    pages.open(&Page {
        plugin: text(hello, "plugin"),
        workspace: text(hello, "workspace"),
        environment: environment(hello)?,
    })
}

pub(super) fn answered(pages: &dyn Pages, hello: &Value) -> Value {
    let on = hello.get("on") == Some(&Value::Bool(true));
    let done = if on {
        opened(pages, hello).map(|address| ("address", string(address)))
    } else {
        let closed = pages.close(text(hello, "plugin"));
        closed.map(|was| ("was", Value::Bool(was)))
    };
    match done {
        Ok(said) => object(vec![("type", string("page")), said]),
        Err(problem) => object(vec![("type", string("error")), ("text", string(problem))]),
    }
}
