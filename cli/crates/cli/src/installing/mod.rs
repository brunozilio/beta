use crate::app::plugins::Shelf;
use commands::Plugins;
use std::io::Write;
use words::tr;

const PLUGINS: &str = "plugins";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    List,
    Install(String),
    Update(String),
    Remove(String),
}

pub fn help() -> String {
    tr!(
        "{0} plugins list shows the installed plugins; {0} plugins install <owner/repo>[/plugin][@tag] installs one from its GitHub release (or builds it from the repository), an https:// git address or a folder; {0} plugins update <name> brings one to its latest release; {0} plugins remove <name> removes one.",
        sys::brand::name()
    )
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let [first, rest @ ..] = args else {
        return Ok(None);
    };
    if first != PLUGINS {
        return Ok(None);
    }
    let words: Vec<&str> = rest.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] | ["list"] => Ok(Some(Asked::List)),
        ["install", from] => Ok(Some(Asked::Install((*from).to_string()))),
        ["update", name] => Ok(Some(Asked::Update((*name).to_string()))),
        ["remove", name] => Ok(Some(Asked::Remove((*name).to_string()))),
        _ => Err(help()),
    }
}

pub fn run(asked: &Asked) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    let mut out = std::io::stdout();
    if *asked == Asked::List {
        let loaded = crate::app::plugins::added(Vec::new(), &home);
        let shelf = Shelf::new(&home, loaded.plugged, Vec::new());
        told(&shelf, asked, &mut out)?;
        for problem in &loaded.problems {
            let _ = writeln!(out, "{}", words::translate(problem));
        }
        return Ok(());
    }
    told(&Shelf::new(&home, Vec::new(), Vec::new()), asked, &mut out)
}

fn told(shelf: &dyn Plugins, asked: &Asked, out: &mut dyn Write) -> Result<(), String> {
    let said = match asked {
        Asked::List => {
            let installed = shelf.installed();
            if installed.is_empty() {
                tr!("No plugin is installed.").to_string()
            } else {
                let lines: Vec<String> = installed
                    .iter()
                    .map(commands::views::plugins::line)
                    .collect();
                lines.join("\n")
            }
        }
        Asked::Install(from) => {
            let plugged = shelf.install(from)?;
            tr!(
                "Installed the plugin {} {}; it starts with the program.",
                plugged.name,
                plugged.version
            )
        }
        Asked::Update(name) => {
            let plugged = shelf.update(name)?;
            tr!(
                "Updated the plugin {} to {}; it starts with the program.",
                plugged.name,
                plugged.version
            )
        }
        Asked::Remove(name) => {
            shelf.remove(name)?;
            tr!("Removed the plugin {}.", name)
        }
    };
    let _ = writeln!(out, "{said}");
    Ok(())
}

#[cfg(test)]
mod tests;
