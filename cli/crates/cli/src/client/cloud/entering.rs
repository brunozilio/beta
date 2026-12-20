use super::Cloud;
use crate::screen::{Announced, Screen, Signing, signing};
use encoding::sha256::sha256_hex;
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

fn exchanged(with: &With, address: &str, (code, verifier): (&str, &str)) -> Result<Cloud, String> {
    let text = |text: &str| Value::String(text.to_string());
    let body = Value::Object(vec![
        ("code".to_string(), text(code)),
        ("verifier".to_string(), text(verifier)),
    ]);
    let headers = [("Content-Type".to_string(), "application/json".to_string())];
    let url = format!("{address}/api/connect/code");
    let reply = with.http.post(&url, &headers, &body.to_json())?;
    let answer = read(&reply.body);
    let token = answer.get("token").and_then(Value::as_str);
    let token = token.ok_or_else(|| {
        tr!("the server did not accept the sign-in; run /connect again").to_string()
    })?;
    Ok(Cloud {
        address: address.to_string(),
        token: token.to_string(),
    })
}

fn signed(with: &With, address: &str) -> Result<Cloud, String> {
    known(with.http, address)?;
    let listened = with.callback.listen(0, PATH)?;
    let (state, verifier) = (Random.token(32), Random.token(64));
    if state.len() != 32 || verifier.len() != 64 {
        return Err(tr!("this machine gave no random token; try again").to_string());
    }
    let asked = form(&[
        ("redirect", listened.redirect.as_str()),
        ("state", state.as_str()),
        ("challenge", sha256_hex(verifier.as_bytes()).as_str()),
        ("device", remote::address::computer().as_str()),
    ]);
    let page = format!("{address}/own/connect?{asked}");
    with.browser.open(&page, None)?;
    let arrived = with.callback.next(listened.listener, &state, &[])?;
    let done = with
        .callback
        .code(arrived.answer)
        .and_then(|code| exchanged(with, address, (&code, &verifier)));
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
