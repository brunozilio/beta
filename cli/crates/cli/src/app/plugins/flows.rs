use super::{described, installed, opened};
use builtin::workflows::{Shipped, shelf_of, shelve};
use commands::Plugged;
use plugin::host::Opened;
use plugin::manifest::FILE;
use std::fs;
use std::path::Path;
use std::time::SystemTime;
use words::tr;

fn kept(home: &str, opened: &mut Opened) -> Result<usize, String> {
    let flows = std::mem::take(&mut opened.workflows);
    let shipped: Vec<Shipped> = flows
        .into_iter()
        .map(|flow| Shipped {
            name: flow.name,
            document: flow.document,
            flow: flow.flow,
        })
        .collect();
    let plugin = opened.manifest.name.clone();
    shelve(&local::files::Files, home, &plugin, &shipped)?;
    Ok(shipped.len())
}

fn not_kept(plugin: &str, why: &str) -> String {
    tr!(
        "The workflows of the plugin {} were not kept: {}",
        plugin,
        words::translate(why)
    )
}

pub fn shelved(home: &str, opened: &mut Opened, shown: &mut Plugged, problems: &mut Vec<String>) {
    match kept(home, opened) {
        Err(why) => problems.push(not_kept(&opened.manifest.name, &why)),
        Ok(0) => {}
        Ok(1) => shown.offers.push(tr!("1 workflow").to_string()),
        Ok(many) => shown.offers.push(tr!("{} workflows", many)),
    }
}

fn changed(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|found| found.modified()).ok()
}

fn stale(home: &str, folder: &Path, plugin: &str, command: &str) -> bool {
    let shelf = shelf_of(home, plugin);
    let Some(kept) = changed(Path::new(&shelf)) else {
        return true;
    };
    let made = [folder.join(FILE), folder.join(command)];
    made.iter()
        .filter_map(|path| changed(path))
        .any(|made| made > kept)
}

pub fn refreshed(home: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for folder in installed(home) {
        let Ok(manifest) = described(&folder) else {
            continue;
        };
        if !stale(home, &folder, &manifest.name, &manifest.command) {
            continue;
        }
        let shelved = opened(&folder).and_then(|mut opened| kept(home, &mut opened));
        if let Err(why) = shelved {
            problems.push(not_kept(&manifest.name, &why));
        }
    }
    problems
}
