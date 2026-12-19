use json::Value;

mod filter;
mod users;

pub use users::User;

const ERROR: &str = "urn:ietf:params:scim:api:messages:2.0:Error";
const LIST: &str = "urn:ietf:params:scim:api:messages:2.0:ListResponse";
const USER: &str = "urn:ietf:params:scim:schemas:core:2.0:User";
const ROOT: &str = "/scim/v2";
const MOST: usize = 200;

pub trait Directory: Send + Sync {
    fn all(&self) -> Vec<User>;

    fn put(&self, user: User) -> Result<(), String>;

    fn remove(&self, id: &str) -> Result<(), String>;

    fn fresh_id(&self) -> Result<String, String>;
}

pub struct Asked<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    pub body: &'a [u8],
}

pub type Answer = (u16, Option<Value>);

pub(crate) fn object(fields: Vec<(&str, Value)>) -> Value {
    let each = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(each).collect())
}

pub(crate) fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

fn schemas(name: &str) -> (&'static str, Value) {
    ("schemas", Value::Array(vec![string(name)]))
}

fn refused(status: u16, why: &str) -> Answer {
    let body = object(vec![
        schemas(ERROR),
        ("status", string(&status.to_string())),
        ("detail", string(why)),
    ]);
    (status, Some(body))
}

fn listed(found: &[Value], total: usize) -> Value {
    object(vec![
        schemas(LIST),
        ("totalResults", Value::Number(total as f64)),
        ("startIndex", Value::Number(1.0)),
        ("itemsPerPage", Value::Number(found.len() as f64)),
        ("Resources", Value::Array(found.to_vec())),
    ])
}

fn config() -> Value {
    let on = |supported: bool| object(vec![("supported", Value::Bool(supported))]);
    object(vec![
        schemas("urn:ietf:params:scim:schemas:core:2.0:ServiceProviderConfig"),
        ("patch", on(true)),
        ("bulk", on(false)),
        ("filter", on(true)),
        ("changePassword", on(false)),
        ("sort", on(false)),
        ("etag", on(false)),
        ("authenticationSchemes", Value::Array(Vec::new())),
    ])
}

pub fn answer(directory: &dyn Directory, asked: &Asked) -> Answer {
    let Some(path) = asked.path.strip_prefix(ROOT) else {
        return refused(404, "there is nothing here");
    };
    let mut parts = path.trim_matches('/').splitn(2, '/');
    let (kind, id) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let body = || {
        let text = String::from_utf8_lossy(asked.body);
        json::parse(&text)
            .ok()
            .filter(|body| body.as_object().is_some())
    };
    match (asked.method, kind, id) {
        ("GET", "ServiceProviderConfig", "") => (200, Some(config())),
        ("GET", "Groups" | "Schemas" | "ResourceTypes", "") => (200, Some(listed(&[], 0))),
        ("GET", "Users", "") => users(directory, asked.query),
        ("POST", "Users", "") => match body() {
            Some(body) => create(directory, &body),
            None => refused(400, "the body must be a JSON object"),
        },
        ("GET" | "PUT" | "PATCH" | "DELETE", "Users", id) if !id.is_empty() => {
            let Some(user) = directory.all().into_iter().find(|each| each.id == id) else {
                return refused(404, "there is no such user");
            };
            match asked.method {
                "GET" => (200, Some(user.value())),
                "DELETE" => match directory.remove(id) {
                    Ok(()) => (204, None),
                    Err(problem) => refused(500, &problem),
                },
                method => match body() {
                    Some(body) => change(directory, user, (method, &body)),
                    None => refused(400, "the body must be a JSON object"),
                },
            }
        }
        _ => refused(
            404,
            "only Users are kept here; roles come from the sign-in's groups",
        ),
    }
}

fn users(directory: &dyn Directory, query: &str) -> Answer {
    let wanted = match filter::read(query) {
        Ok(wanted) => wanted,
        Err(problem) => return refused(400, &problem),
    };
    let all = directory.all();
    let found: Vec<Value> = all
        .iter()
        .filter(|user| wanted.as_ref().is_none_or(|wanted| wanted.takes(user)))
        .map(User::value)
        .collect();
    let shown = &found[..found.len().min(MOST)];
    (200, Some(listed(shown, found.len())))
}

fn create(directory: &dyn Directory, body: &Value) -> Answer {
    let made = directory.fresh_id().and_then(|id| User::read(id, body));
    let user = match made {
        Ok(user) => user,
        Err(problem) => return refused(400, &problem),
    };
    let same = |each: &User| each.name.eq_ignore_ascii_case(&user.name);
    if directory.all().iter().any(same) {
        return refused(409, "that userName is already here");
    }
    let value = user.value();
    match directory.put(user) {
        Ok(()) => (201, Some(value)),
        Err(problem) => refused(500, &problem),
    }
}

fn change(directory: &dyn Directory, user: User, (method, body): (&str, &Value)) -> Answer {
    let changed = match method {
        "PUT" => User::read(user.id.clone(), body),
        _ => user.patched(body),
    };
    let changed = match changed {
        Ok(changed) => changed,
        Err(problem) => return refused(400, &problem),
    };
    let value = changed.value();
    match directory.put(changed) {
        Ok(()) => (200, Some(value)),
        Err(problem) => refused(500, &problem),
    }
}

#[cfg(test)]
mod tests;
