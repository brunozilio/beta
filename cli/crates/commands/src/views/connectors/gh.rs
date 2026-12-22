use super::catalog::Preset;
use super::connect::{self, Secret};
use super::connecting;
use crate::app::App;
use sdk::ports::{Environment, Shell};
use words::tr;

const TOKEN: &str = "gh auth token --hostname github.com";
const OWN: &str = "GH_CONFIG_DIR";
const WAIT_MS: u64 = 10_000;

pub fn signed(app: &mut App, preset: &Preset) -> Result<(), String> {
    lent(app.limited, app.host.env)?;
    let token = token(app.host.lent.shell)?;
    let values = vec![(preset.token.clone(), token)];
    connecting(app, &preset.label, |app| {
        connect::connect(app, &preset.name, ("", ""), Secret::Kept(values))
    })
}

fn lent(limited: bool, env: &dyn Environment) -> Result<(), String> {
    match limited && env.var(OWN).is_none() {
        true => Err(tr!("connect your own GitHub in My account first").to_string()),
        false => Ok(()),
    }
}

fn token(shell: &dyn Shell) -> Result<String, String> {
    let ran = shell.run(TOKEN, ".", WAIT_MS);
    let ran = ran.ok().filter(|ran| ran.status == 0);
    let token = ran.map(|ran| ran.text.trim().to_string());
    let token = token.filter(|token| !token.is_empty() && !token.contains(char::is_whitespace));
    token.ok_or_else(|| {
        tr!("gh is not signed in to GitHub here; install gh, run gh auth login and connect again, or use a token").to_string()
    })
}

#[cfg(test)]
mod tests;
