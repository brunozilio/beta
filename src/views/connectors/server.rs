use super::connect::connect;
use super::listing::choose;
use super::signin;
use crate::app::App;
use crate::commands::BACK;
use crate::screen::lock;
use builtin::tools::connector::grant::Grant;
use std::io::Write;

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

pub fn guided<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    let asked = lock(&app.ui).text("Address of the MCP server, such as mcp.example.com/mcp")?;
    let Some(url) = asked else {
        return Ok(());
    };
    let picked = lock(&app.ui).choose("How the server authenticates", &[], &AUTHENTICATIONS)?;
    let url = addressed(&url);
    let grant = match picked {
        None => return Ok(()),
        Some(0) => None,
        Some(1) => match lock(&app.ui).secret(TOKEN)? {
            Some(access) => Some(Grant {
                access,
                ..Grant::default()
            }),
            None => return Ok(()),
        },
        Some(2) => return signed(app, &named(&url), &url),
        Some(_) => return choose(app),
    };
    connect(app, &named(&url), (&url, ""), grant)
}

pub fn signed<W: Write + Send>(app: &mut App<W>, name: &str, url: &str) -> Result<(), String> {
    let url = addressed(url);
    app.screen
        .notice_for_now("Sign in on the browser; this waits for you to finish there.")?;
    let signed = signin::mcp(app.host, &url);
    app.screen.withdraw()?;
    connect(app, name, (&url, ""), Some(signed?))
}

pub fn addressed(url: &str) -> String {
    match url.is_empty() || url.contains("://") {
        true => url.to_string(),
        false => format!("https://{url}"),
    }
}
