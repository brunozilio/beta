use super::connect::{self, Secret};
use super::{connecting, filled, signin};
use crate::app::App;
use crate::console::Step;
use builtin::tools::connector::grant::{self, Grant};
use words::tr;

fn authentications() -> [&'static str; 3] {
    [
        tr!("No authentication"),
        tr!("Authorization: a token sent with each call"),
        tr!("OAuth: sign in on the browser"),
    ]
}

pub fn named(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', ':', '?']).next().unwrap_or("");
    let labels: Vec<&str> = host.split('.').filter(|label| !label.is_empty()).collect();
    let label = match labels.len() {
        0 => "mcp",
        1 => labels[0],
        count => labels[count - 2],
    };
    let plain = |letter: char| match letter.to_ascii_lowercase() {
        kept if kept.is_ascii_lowercase() || kept.is_ascii_digit() => kept,
        _ => '_',
    };
    label.chars().map(plain).collect()
}

pub fn guided(app: &mut App) -> Result<(), String> {
    let ways = authentications();
    let steps = [
        Step {
            header: tr!("Address").to_string(),
            title: tr!("Address of the MCP server, such as mcp.example.com/mcp").to_string(),
            ..Step::default()
        },
        Step {
            header: tr!("Sign-in").to_string(),
            title: tr!("How the server authenticates").to_string(),
            choices: ways.iter().map(|way| way.to_string()).collect(),
            ..Step::default()
        },
        Step {
            header: tr!("Token").to_string(),
            title: tr!("Token of the server, kept hidden").to_string(),
            secret: true,
            needs: Some((1, ways[1].to_string())),
            ..Step::default()
        },
    ];
    let Some(answers) = filled(app, &steps)? else {
        return Ok(());
    };
    let [url, how, token] = answers.as_slice() else {
        return Ok(());
    };
    let url = addressed(url.trim());
    let secret = match how.as_str() {
        way if way == ways[1] => Secret::Grant(Grant {
            access: token.trim().to_string(),
            ..Grant::default()
        }),
        way if way == ways[2] => return signed(app, &named(&url), &url),
        _ => Secret::Open,
    };
    let name = named(&url);
    connecting(app, &name, |app| connect::mcp(app, &name, &url, secret))
}

pub fn tokened(app: &mut App, name: &str, url: &str) -> Result<(), String> {
    let url = addressed(url);
    let typed = app
        .console
        .secret(tr!("Token of the server, kept hidden"))?;
    let Some(token) = typed.filter(|token| !token.trim().is_empty()) else {
        return Ok(());
    };
    let secret = Secret::Grant(Grant {
        access: token.trim().to_string(),
        ..Grant::default()
    });
    connecting(app, name, |app| connect::mcp(app, name, &url, secret))
}

pub fn signed(app: &mut App, name: &str, url: &str) -> Result<(), String> {
    let url = addressed(url);
    let host = app.host;
    let held = grant::of(host.lent.vault, name)
        .ok()
        .flatten()
        .unwrap_or_default();
    let kept: Vec<String> = held.scope.split_whitespace().map(str::to_string).collect();
    let mut grant = None;
    let title = tr!("Connect {}", name);
    let finished = app.console.signing(&title, host.lent.callback, &mut || {
        grant = Some(signin::mcp(host, &url, &kept));
    });
    app.console.withdraw()?;
    match (finished?, grant) {
        (true, Some(grant)) => connect::mcp(app, name, &url, Secret::Grant(grant?)),
        _ => Ok(()),
    }
}

pub fn addressed(url: &str) -> String {
    match url.is_empty() || url.contains("://") {
        true => url.to_string(),
        false => format!("https://{url}"),
    }
}
