use sdk::Platform;
use serve::{Machine, Named};
use std::env;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

pub(crate) fn home(chosen: Option<String>, user: Option<String>) -> Result<String, String> {
    let variable = sys::brand::variable("HOME");
    if let Some(chosen) = chosen.filter(|chosen| !chosen.is_empty()) {
        return Ok(chosen);
    }
    let user = user.filter(|user| !user.is_empty());
    let user =
        user.ok_or_else(|| format!("set HOME or {variable} to choose where the logs live"))?;
    Ok(format!("{user}/{}", sys::brand::home()))
}

fn build() -> String {
    let modified = env::current_exe()
        .ok()
        .and_then(|path| path.metadata().ok()?.modified().ok());
    let since = modified.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| since.as_secs()).to_string()
}

struct Started {
    home: String,
    engine: Named,
}

fn started() -> Result<Started, String> {
    let home = home(
        env::var(sys::brand::variable("HOME")).ok(),
        env::var("HOME").ok(),
    )?;
    let level = env::var(machine::log::variable()).unwrap_or_default();
    machine::log::start(&home, &level)?;
    let engine = Named {
        name: sys::brand::name().to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        build: build(),
    };
    Ok(Started { home, engine })
}

pub(crate) fn machine() -> Result<Machine, String> {
    let Started { home, engine } = started()?;
    Ok(Machine {
        http: Arc::new(machine::http::Http),
        clock: Arc::new(machine::clock::Clock),
        random: Arc::new(machine::random::Random),
        platform: Platform {
            os: env::consts::OS.to_string(),
            arch: env::consts::ARCH.to_string(),
        },
        engine,
        home,
    })
}

pub(crate) fn runs() -> Result<runs::Machine, String> {
    let Started { home, engine } = started()?;
    Ok(runs::Machine {
        http: Arc::new(machine::http::Http),
        clock: Arc::new(machine::clock::Clock),
        random: Arc::new(machine::random::Random),
        engine: runs::Named {
            name: engine.name,
            version: engine.version,
            build: engine.build,
        },
        home,
    })
}

#[cfg(test)]
mod tests;
