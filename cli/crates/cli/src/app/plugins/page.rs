use super::{described, installed, native};
use std::fs;
use std::path::{Path, PathBuf};

mod health;
mod keeper;
mod running;

pub use keeper::Keeper;

const LOCAL: [&str; 2] = ["http://127.0.0.1:", "http://localhost:"];
const BOARD: &str = "board";
const PAGES: &str = "pages";

pub fn announced(log: &str) -> Option<String> {
    let start = LOCAL.iter().filter_map(|prefix| log.find(prefix)).min()?;
    let address: String = log[start..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '/' | '.' | '-' | '_'))
        .collect();
    let port = address.rsplit(':').next().unwrap_or("");
    let numbered = port
        .split('/')
        .next()
        .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()));
    numbered.then_some(address)
}

fn board() -> Option<PathBuf> {
    let running = std::env::current_exe().ok()?;
    let board = running
        .parent()?
        .join(format!("{}-{BOARD}", sys::brand::name()));
    board.is_file().then_some(board)
}

pub fn offered(home: &str) -> Vec<String> {
    let mut found: Vec<String> = board()
        .map(|_| native::NAME.to_string())
        .into_iter()
        .collect();
    found.extend(
        installed(home)
            .iter()
            .filter_map(|folder| described(folder).ok())
            .filter(|manifest| manifest.page.is_some())
            .map(|manifest| manifest.name),
    );
    found
}

fn built_in(home: &str) -> Result<(PathBuf, PathBuf), String> {
    let program = board().ok_or_else(|| {
        format!(
            "the board of the development workflow is not installed beside {}; run make compile with bun on the PATH",
            sys::brand::name()
        )
    })?;
    let folder = Path::new(home).join(PAGES).join(native::NAME);
    fs::create_dir_all(&folder)
        .map_err(|error| format!("cannot create {}: {error}", folder.display()))?;
    Ok((folder, program))
}

fn found(home: &str, plugin: &str) -> Result<(PathBuf, PathBuf), String> {
    if plugin == native::NAME {
        return built_in(home);
    }
    for folder in installed(home) {
        if let Ok(manifest) = described(&folder)
            && manifest.name == plugin
        {
            let page = manifest
                .page
                .ok_or_else(|| format!("the plugin {plugin} serves no web page"))?;
            let program = folder.join(&page);
            if !program.is_file() {
                return Err(format!(
                    "the plugin {plugin} names its web page {page}, which is not in {}; update it with /plugins update {plugin}",
                    folder.display()
                ));
            }
            return Ok((folder, program));
        }
    }
    Err(format!(
        "no plugin named {plugin} is installed; /plugins lists them"
    ))
}

#[cfg(test)]
mod tests;
