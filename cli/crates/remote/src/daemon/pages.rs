use json::Value;

use crate::value::{object, string, text};

const MOST_VARIABLES: usize = 1_000;
const LARGEST_ENVIRONMENT: usize = 1 << 20;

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

pub(crate) fn carried(environment: &[(String, String)]) -> Value {
    let pairs = environment
        .iter()
        .map(|(name, value)| (name.clone(), string(value.as_str())));
    Value::Object(pairs.collect())
}

fn variable(name: &str, value: &Value) -> Option<(String, String)> {
    let value = value.as_str()?;
    let plain = !name.is_empty() && !name.contains(['=', '\0']) && !value.contains('\0');
    plain.then(|| (name.to_string(), value.to_string()))
}

fn environment(body: &Value) -> Result<Vec<(String, String)>, String> {
    let Some(given) = body.get("environment") else {
        return Ok(Vec::new());
    };
    let refused = || {
        format!(
            "An environment is up to {MOST_VARIABLES} text variables of {LARGEST_ENVIRONMENT} bytes in all, with no NUL and no = in a name."
        )
    };
    let pairs = given.as_object().ok_or_else(refused)?;
    let size: usize = pairs
        .iter()
        .map(|(name, value)| name.len() + value.as_str().map_or(0, str::len))
        .sum();
    if pairs.len() > MOST_VARIABLES || size > LARGEST_ENVIRONMENT {
        return Err(refused());
    }
    pairs
        .iter()
        .map(|(name, value)| variable(name, value).ok_or_else(refused))
        .collect()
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

#[cfg(test)]
mod tests;
