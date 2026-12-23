use crate::port::{App, Window};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub app: App,
    pub command: Vec<String>,
}

fn words(exec: &str) -> Vec<String> {
    let (mut words, mut word, mut quoted) = (Vec::new(), String::new(), false);
    for letter in exec.chars() {
        match letter {
            '"' => quoted = !quoted,
            ' ' if !quoted => words.push(std::mem::take(&mut word)),
            _ => word.push(letter),
        }
    }
    words.push(word);
    words.retain(|word| !word.is_empty() && !word.starts_with('%'));
    words
}

pub fn entry(stem: &str, text: &str) -> Option<Entry> {
    let section = text.split("[Desktop Entry]").nth(1)?;
    let section = section.split("\n[").next().unwrap_or_default();
    let value = |key: &str| {
        let found = section.lines().find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| value.trim().to_string())
        });
        found.filter(|value| !value.is_empty())
    };
    if value("NoDisplay").as_deref() == Some("true") {
        return None;
    }
    Some(Entry {
        app: App {
            id: value("StartupWMClass").unwrap_or_else(|| stem.to_string()),
            name: value("Name")?,
        },
        command: words(&value("Exec")?),
    })
}

fn folder(path: &Path, found: &mut Vec<Entry>) {
    let Ok(files) = fs::read_dir(path) else {
        return;
    };
    for file in files.flatten() {
        let path = file.path();
        let stem = path.file_stem().and_then(|each| each.to_str());
        let desktop = path.extension().is_some_and(|each| each == "desktop");
        if let (true, Some(stem), Ok(text)) = (desktop, stem, fs::read_to_string(&path)) {
            found.extend(entry(stem, &text));
        }
    }
}

pub fn installed(home: &str) -> Vec<Entry> {
    let mut found = Vec::new();
    let folders = [
        PathBuf::from(home).join(".local/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
    ];
    for path in folders {
        folder(&path, &mut found);
    }
    found
}

pub fn merged(windows: &[Window], installed: &[Entry]) -> Vec<App> {
    let mut apps: Vec<App> = Vec::new();
    for window in windows {
        let known = installed
            .iter()
            .find(|each| each.app.id.eq_ignore_ascii_case(&window.app));
        let name = known.map_or_else(|| window.app.clone(), |each| each.app.name.clone());
        if !apps.iter().any(|app| app.id == window.app) {
            apps.push(App {
                id: window.app.clone(),
                name,
            });
        }
    }
    for each in installed {
        if !apps
            .iter()
            .any(|app| app.id.eq_ignore_ascii_case(&each.app.id))
        {
            apps.push(each.app.clone());
        }
    }
    apps
}

pub fn launch(entry: &Entry) -> Result<(), String> {
    let (program, rest) = entry
        .command
        .split_first()
        .ok_or("that application has no command to start it")?;
    let mut child = Command::new(program)
        .args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot start {}: {error}", entry.app.name))?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
