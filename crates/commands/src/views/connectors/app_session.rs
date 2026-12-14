use super::catalog::{AppSession, Preset};
use super::{connect, connecting};
use crate::app::App;
use crate::extension::Catch;
use json::Value;
use sdk::ports::{Head, Http};
use words::tr;

const LONGEST: u64 = 900;
const SIGNED_OUT: u16 = 202;

type Pairs = Vec<(String, String)>;

fn headers(cookies: &str, json: bool) -> Pairs {
    let mut sent = vec![
        ("Accept", "application/json"),
        ("X-Csrf-Bypass", "yes"),
        ("Cookie", cookies),
    ];
    if json {
        sent.push(("Content-Type", "application/json"));
    }
    let owned = |(name, value): (&str, &str)| (name.to_string(), value.to_string());
    sent.into_iter().map(owned).collect()
}

fn posted(http: &dyn Http, url: &str, sent: &Pairs, body: &str) -> Result<(Head, String), String> {
    let mut answer = Vec::new();
    let head = http.stream(url, sent, body, &mut |_, chunk| {
        answer.extend_from_slice(chunk);
        true
    })?;
    match head.status {
        200..=299 => Ok((head, String::from_utf8_lossy(&answer).into_owned())),
        status => Err(tr!("{} answered {}; try again in a moment", url, status)),
    }
}

pub fn cookies(head: &Head) -> String {
    let set = head
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("set-cookie"));
    let pairs = set
        .filter_map(|(_, value)| value.split(';').next())
        .map(str::trim);
    let pairs: Vec<&str> = pairs.filter(|pair| pair.contains('=')).collect();
    pairs.join("; ")
}

pub fn merged(held: &str, fresh: &str) -> String {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let all = held.split(';').chain(fresh.split(';')).map(str::trim);
    for pair in all.filter(|pair| pair.contains('=')) {
        let name = pair.split('=').next().unwrap_or("").to_string();
        match pairs.iter_mut().find(|(known, _)| *known == name) {
            Some(found) => found.1 = pair.to_string(),
            None => pairs.push((name, pair.to_string())),
        }
    }
    let pairs: Vec<String> = pairs.into_iter().map(|(_, pair)| pair).collect();
    pairs.join("; ")
}

fn meta<'a>(answer: &'a Value, key: &str) -> Option<&'a Value> {
    answer.get("meta")?.get(key)
}

pub fn started(http: &dyn Http, session: &AppSession) -> Result<(String, String), String> {
    let url = format!("{}{}", session.site, session.start);
    let (head, body) = posted(http, &url, &headers("", true), &session.asked)?;
    let answer = json::parse(&body).unwrap_or(Value::Null);
    let id = meta(&answer, "id").and_then(Value::as_str).unwrap_or("");
    let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    let held = cookies(&head);
    match id.is_empty() || !id.chars().all(plain) || held.is_empty() {
        true => Err(tr!("the sign-in did not start; try again in a moment").to_string()),
        false => Ok((id.to_string(), held)),
    }
}

pub fn secret(caught: &str) -> Result<String, String> {
    let answer = json::parse(caught).unwrap_or(Value::Null);
    let found = meta(&answer, "g_secret")
        .and_then(Value::as_str)
        .unwrap_or("");
    match found.is_empty() {
        true => Err(tr!("the browser did not grant the sign-in; connect again").to_string()),
        false => Ok(found.to_string()),
    }
}

fn redeemed(
    http: &dyn Http,
    session: &AppSession,
    held: &str,
    grant: &str,
) -> Result<String, String> {
    let url = format!("{}{}", session.site, session.redeem);
    let body = Value::Object(vec![(
        "g_secret".to_string(),
        Value::String(grant.to_string()),
    )]);
    let (head, _) = posted(http, &url, &headers(held, true), &body.to_json())?;
    Ok(merged(held, &cookies(&head)))
}

pub fn account(http: &dyn Http, session: &AppSession, cookies: &str) -> Result<String, String> {
    let sent = headers(cookies, false);
    let reply = http.get(&format!("{}{}", session.site, session.state), &sent)?;
    let answer = json::parse(&reply.body).unwrap_or(Value::Null);
    let user = meta(&answer, "users")
        .and_then(Value::as_array)
        .and_then(|users| users.first());
    let id = user.and_then(|user| user.get("id")).and_then(Value::as_str);
    let (true, Some(id)) = (reply.status != SIGNED_OUT && reply.status < 300, id) else {
        return Err(tr!(
            "the session has no account; sign in to Figma in the browser and connect again"
        )
        .to_string());
    };
    let path = session.user.replace("{fuid}", id);
    let checked = http.get(&format!("{}{path}", session.site), &sent)?;
    if checked.status >= 300 {
        return Err(tr!(
            "the account could not be read ({}); connect again",
            checked.status
        ));
    }
    let label = ["handle", "name", "email"]
        .iter()
        .find_map(|key| user?.get(key)?.as_str().filter(|text| !text.is_empty()));
    Ok(label.unwrap_or(id).to_string())
}

pub fn catch(session: &AppSession, id: &str) -> Catch {
    let name = sys::brand::name();
    let renamed =
        |(find, replace): &(String, String)| (find.clone(), replace.replace("{name}", name));
    Catch {
        url: format!("{}{}", session.site, session.grant.replace("{id}", id)),
        pattern: format!("{}{}", session.site, session.caught.replace("{id}", id)),
        renames: session.renames.iter().map(renamed).collect(),
        seconds: LONGEST,
    }
}

pub fn signed(app: &mut App, preset: &Preset, session: &AppSession) -> Result<(), String> {
    if app.extension.connected()?.is_empty() {
        return Err(tr!(
            "signing in to {} goes through your browser; connect it with /browser and try again",
            preset.label
        ));
    }
    let (host, extension) = (app.host, app.extension);
    let (id, held) = started(host.http, session)?;
    let asked = catch(session, &id);
    let mut caught = None;
    let title = tr!("Connect {}", preset.label);
    let finished = app.console.signing(&title, host.lent.callback, &mut || {
        caught = Some(extension.capture(&asked, &|| host.lent.callback.cancelled()));
    });
    app.console.withdraw()?;
    let (true, Some(caught)) = (finished?, caught) else {
        return Ok(());
    };
    let grant = secret(&caught?)?;
    connecting(app, &preset.label, |app| {
        let cookies = redeemed(host.http, session, &held, &grant)?;
        let label = account(host.http, session, &cookies)?;
        let values = vec![(session.key.to_string(), cookies)];
        connect::session(app, preset, &session.headers, values)?;
        app.console.brief(&tr!(
            "Connected {} as {}, with your own session.",
            preset.name,
            label
        ))
    })
}

#[cfg(test)]
mod tests;
