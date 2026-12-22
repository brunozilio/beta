use super::Cloud;
use crate::screen::{Announced, Screen, Signing, signing};
use encoding::base64::encode_url;
use encoding::sha256::sha256;
use json::Value;
use local::callback::Callback;
use machine::random::Random;
use providers::support::oauth::form;
use sdk::ports::{Browser, Http, Random as _};
use std::io::Write;
use std::time::Duration;
use words::tr;

const WAIT: Duration = Duration::from_secs(10 * 60);
const PATH: &str = "/callback";

struct With<'a> {
    http: &'a dyn Http,
    callback: &'a dyn sdk::ports::Callback,
    browser: &'a dyn Browser,
}

fn read(body: &str) -> Value {
    json::parse(body).unwrap_or(Value::Null)
}

fn known(http: &dyn Http, address: &str) -> Result<(), String> {
    let reply = http.get(&format!("{address}/api/me"), &[])?;
    match read(&reply.body).get("terminals") {
        Some(Value::Bool(true)) => Ok(()),
        _ => Err(tr!(
            "{0} is not a {1} server that takes terminals; check the address, or update the {1} there",
            address,
            sys::brand::name()
        )),
    }
}

fn failed() -> String {
    tr!("the server did not accept the sign-in; run /connect again").to_string()
}

fn registered(http: &dyn Http, address: &str, redirect: &str) -> Result<String, String> {
    let text = |text: String| Value::String(text);
    let name = format!(
        "{} · {}",
        toolbox::brand::title(),
        remote::address::computer()
    );
    let body = Value::Object(vec![
        ("client_name".to_string(), text(name)),
        (
            "redirect_uris".to_string(),
            Value::Array(vec![text(redirect.to_string())]),
        ),
    ]);
    let headers = [("Content-Type".to_string(), "application/json".to_string())];
    let url = format!("{address}/oauth/register");
    let answer = read(&http.post(&url, &headers, &body.to_json())?.body);
    let client = answer.get("client_id").and_then(Value::as_str);
    client.map(str::to_string).ok_or_else(|| {
        tr!(
            "{0} is not a {1} server that takes terminals; check the address, or update the {1} there",
            address,
            sys::brand::name()
        )
    })
}

struct Asked<'a> {
    client: &'a str,
    redirect: &'a str,
    verifier: &'a str,
}

fn exchanged(with: &With, address: &str, (asked, code): (&Asked, &str)) -> Result<Cloud, String> {
    let body = form(&[
        ("grant_type", "authorization_code"),
        ("client_id", asked.client),
        ("redirect_uri", asked.redirect),
        ("code_verifier", asked.verifier),
        ("code", code),
    ]);
    let kind = "application/x-www-form-urlencoded".to_string();
    let headers = [("Content-Type".to_string(), kind)];
    let url = format!("{address}/oauth/token");
    let answer = read(&with.http.post(&url, &headers, &body)?.body);
    let token = answer.get("access_token").and_then(Value::as_str);
    Ok(Cloud {
        address: address.to_string(),
        token: token.ok_or_else(failed)?.to_string(),
    })
}

fn signed(with: &With, address: &str) -> Result<Cloud, String> {
    known(with.http, address)?;
    let listened = with.callback.listen(0, PATH)?;
    let (state, verifier) = (Random.token(32), Random.token(64));
    if state.len() != 32 || verifier.len() != 64 {
        return Err(tr!("this machine gave no random token; try again").to_string());
    }
    let client = registered(with.http, address, &listened.redirect)?;
    let given = Asked {
        client: &client,
        redirect: &listened.redirect,
        verifier: &verifier,
    };
    let asked = form(&[
        ("response_type", "code"),
        ("client_id", given.client),
        ("redirect_uri", given.redirect),
        ("scope", "terminal"),
        ("state", state.as_str()),
        ("code_challenge", &encode_url(&sha256(verifier.as_bytes()))),
        ("code_challenge_method", "S256"),
    ]);
    with.browser
        .open(&format!("{address}/own/authorize?{asked}"), None)?;
    let arrived = with.callback.next(listened.listener, &state, &[])?;
    let done = with
        .callback
        .code(arrived.answer)
        .and_then(|code| exchanged(with, address, (&given, &code)));
    let problem = done.as_ref().err().map(String::as_str);
    with.callback.finish(arrived.answer, problem)?;
    done
}

pub fn enter<W: Write + Send + 'static>(
    screen: &Screen<W>,
    address: &str,
) -> Result<Option<Cloud>, String> {
    let callback = Callback::new(WAIT);
    let browser = Announced {
        real: &local::browser::Browser,
        screen,
    };
    let with = With {
        http: &local::http::Http,
        callback: &callback,
        browser: &browser,
    };
    let ui = screen.private();
    let on = Signing {
        ui: &ui,
        screen,
        callback: &callback,
        interactive: true,
    };
    signing(&on, &tr!("Connect to {}", address), || {
        signed(&with, address)
    })
}

#[cfg(test)]
mod tests;
