use crate::Host;
use builtin::ai_providers::support::oauth::{challenge, form};
use builtin::tools::connector::grant::{self, Grant};
use builtin::tools::connector::mcp_union as union;
use builtin::tools::connector::oauth::{self, Server, safe};
use json::Value;
use sdk::ports::Http;
use words::tr;

pub use builtin::tools::connector::oauth::parts;

const PATH: &str = "/callback";

fn accept() -> Vec<(String, String)> {
    vec![("Accept".to_string(), "application/json".to_string())]
}

fn text(value: &Value, key: &str) -> String {
    let found = value.get(key).and_then(Value::as_str);
    found.unwrap_or("").to_string()
}

pub fn discovered(http: &dyn Http, url: &str) -> Result<Server, String> {
    let server = oauth::discovered(http, url).ok_or_else(|| {
        tr!("the server does not describe an OAuth sign-in; connect it with a token instead")
    })?;
    if !safe(&server.authorize) || !safe(&server.token) {
        return Err(
            tr!("the server's sign-in addresses are not https; it is not safe to sign in")
                .to_string(),
        );
    }
    if !safe(&server.register) {
        return Err(tr!(
            "the server does not register new clients by itself; connect it with a token instead"
        )
        .to_string());
    }
    Ok(server)
}

pub fn registered(http: &dyn Http, server: &Server, redirect: &str) -> Result<Grant, String> {
    let strings = |items: &[&str]| {
        Value::Array(
            items
                .iter()
                .map(|item| Value::String((*item).to_string()))
                .collect(),
        )
    };
    let body = Value::Object(vec![
        (
            "client_name".to_string(),
            Value::String(sys::brand::name().to_string()),
        ),
        ("redirect_uris".to_string(), strings(&[redirect])),
        (
            "grant_types".to_string(),
            strings(&["authorization_code", "refresh_token"]),
        ),
        ("response_types".to_string(), strings(&["code"])),
        (
            "token_endpoint_auth_method".to_string(),
            Value::String("none".to_string()),
        ),
    ]);
    let mut headers = accept();
    headers.push(("Content-Type".to_string(), "application/json".to_string()));
    let reply = http.post(&server.register, &headers, &body.to_json())?;
    let answer = json::parse(&reply.body).unwrap_or(Value::Null);
    let client_id = text(&answer, "client_id");
    if client_id.is_empty() {
        return Err(tr!(
            "the server refused to register this program ({}); connect it with a token instead",
            reply.status
        ));
    }
    Ok(Grant {
        token_url: server.token.clone(),
        client_id,
        client_secret: text(&answer, "client_secret"),
        ..Grant::default()
    })
}

pub struct Asked<'a> {
    pub client: &'a Grant,
    pub redirect: &'a str,
    pub state: &'a str,
    pub verifier: &'a str,
    pub resource: &'a str,
}

pub fn authorize(server: &Server, asked: &Asked) -> String {
    let scopes = server.scopes.join(" ");
    let challenge = challenge(asked.verifier);
    let mut pairs = vec![
        ("response_type", "code"),
        ("client_id", asked.client.client_id.as_str()),
        ("redirect_uri", asked.redirect),
        ("state", asked.state),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("resource", asked.resource),
    ];
    if !scopes.is_empty() {
        pairs.push(("scope", scopes.as_str()));
    }
    let mark = if server.authorize.contains('?') {
        '&'
    } else {
        '?'
    };
    format!("{}{mark}{}", server.authorize, form(&pairs))
}

fn exchanged(host: &Host, asked: &Asked, code: &str) -> Result<Grant, String> {
    let client = asked.client;
    let mut pairs = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", asked.redirect),
        ("client_id", client.client_id.as_str()),
        ("code_verifier", asked.verifier),
        ("resource", asked.resource),
    ];
    if !client.client_secret.is_empty() {
        pairs.push(("client_secret", client.client_secret.as_str()));
    }
    let mut headers = accept();
    let form_type = "application/x-www-form-urlencoded".to_string();
    headers.push(("Content-Type".to_string(), form_type));
    let reply = host.http.post(&client.token_url, &headers, &form(&pairs))?;
    grant::tokens(&reply.body, host.clock.now_ms(), client)
}

pub fn mcp(host: &Host, url: &str, kept: &[String]) -> Result<Grant, String> {
    let mut server = discovered(host.http, url)?;
    server.scopes = union(&server.scopes, kept);
    let listened = host.lent.callback.listen(0, PATH)?;
    let client = registered(host.http, &server, &listened.redirect)?;
    let (state, verifier) = (host.random.token(32), host.random.token(64));
    let asked = Asked {
        client: &client,
        redirect: &listened.redirect,
        state: &state,
        verifier: &verifier,
        resource: url,
    };
    host.lent.browser.open(&authorize(&server, &asked), None)?;
    let arrived = host.lent.callback.next(listened.listener, &state, &[])?;
    let code = oauth::answered_by(&server, &arrived.query)
        .and_then(|()| host.lent.callback.code(arrived.answer));
    let signed = code.and_then(|code| exchanged(host, &asked, &code));
    host.lent
        .callback
        .finish(arrived.answer, signed.as_ref().err().map(String::as_str))?;
    signed.map(|grant| Grant {
        scope: server.scopes.join(" "),
        ..grant
    })
}

#[cfg(test)]
mod tests;
