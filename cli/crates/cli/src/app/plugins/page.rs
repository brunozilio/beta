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

pub fn retire_board(home: &str) {
    let folder = Path::new(home).join(PAGES).join(native::NAME);
    let own = format!("{}-{BOARD}", sys::brand::name());
    let program = std::env::current_exe().ok();
    let program = program.and_then(|running| Some(running.parent()?.join(own)));
    if folder.is_dir() {
        if let Some(record) = running::kept(&folder) {
            running::stop(&folder, &record);
        }
        if let Some(program) = &program {
            running::retire_former(&folder, program);
        }
        let _ = fs::remove_dir_all(&folder);
    }
    if let Some(program) = program.filter(|program| program.is_file()) {
        let _ = fs::remove_file(program);
    }
}

pub fn offered(home: &str) -> Vec<String> {
    installed(home)
        .iter()
        .filter_map(|folder| described(folder).ok())
        .filter(|manifest| manifest.page.is_some())
        .map(|manifest| manifest.name)
        .collect()
}

fn found(home: &str, plugin: &str) -> Result<(PathBuf, PathBuf), String> {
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
