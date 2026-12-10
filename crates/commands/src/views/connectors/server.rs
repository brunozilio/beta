use super::connect::{Secret, connect};
use super::listing::choose;
use super::signin;
use crate::app::App;
use crate::slash::BACK;
use builtin::tools::connector::grant::Grant;

const TOKEN: &str = "Token of the server";
const AUTHENTICATIONS: [&str; 4] = [
    "No authentication",
    "Authorization: a token sent with each call",
    "OAuth: sign in on the browser",
    BACK,
];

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
    let asked = app
        .console
        .text("Address of the MCP server, such as mcp.example.com/mcp")?;
    let Some(url) = asked else {
        return Ok(());
    };
    let picked = app
        .console
        .choose("How the server authenticates", &[], &AUTHENTICATIONS)?;
    let url = addressed(&url);
    let secret = match picked {
        None => return Ok(()),
        Some(0) => Secret::Open,
        Some(1) => match app.console.secret(TOKEN)? {
            Some(access) => Secret::Grant(Grant {
                access,
                ..Grant::default()
            }),
            None => return Ok(()),
        },
        Some(2) => return signed(app, &named(&url), &url),
        Some(_) => return choose(app),
    };
    connect(app, &named(&url), (&url, ""), secret)
}

pub fn signed(app: &mut App, name: &str, url: &str) -> Result<(), String> {
    let url = addressed(url);
    let host = app.host;
    let mut grant = None;
    let title = format!("Connect {name}");
    let finished = app.console.signing(&title, host.callback, &mut || {
        grant = Some(signin::mcp(host, &url));
    });
    app.console.withdraw()?;
    match (finished?, grant) {
        (true, Some(grant)) => connect(app, name, (&url, ""), Secret::Grant(grant?)),
        _ => Ok(()),
    }
}

pub fn addressed(url: &str) -> String {
    match url.is_empty() || url.contains("://") {
        true => url.to_string(),
        false => format!("https://{url}"),
    }
}
