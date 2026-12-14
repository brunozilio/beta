use super::args::{Wanted, named};
use builtin::tools::glob::Glob;
use sdk::ports::{Files, Shell};
use std::io::Write;
use ui::theme::Theme;
use words::tr;

const LISTED: usize = 1000;
const LIST_MS: u64 = 60_000;
const CLONE_MS: u64 = 600_000;
const DONE: &str = "✓";
const FAILED: &str = "✗";
const SKIPPED: &str = "·";
const WORKING: &str = "↓";

pub struct Ports<'a> {
    pub shell: &'a dyn Shell,
    pub files: &'a dyn Files,
    pub folder: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Cloned,
    Skipped,
    Failed,
}

pub fn clone_all(
    ports: &Ports,
    owner: &str,
    names: &[String],
    (theme, out): (&Theme, &mut dyn Write),
) -> Result<(), String> {
    let outcomes: Vec<Outcome> = names
        .iter()
        .map(|name| one(ports, owner, name, (theme, &mut *out)))
        .collect();
    let count = |wanted: Outcome| outcomes.iter().filter(|each| **each == wanted).count();
    let failed = count(Outcome::Failed);
    if failed > 0 {
        return Err(tr!(
            "{} of {} repositories failed to clone",
            failed,
            names.len()
        ));
    }
    let done = tr!(
        "cloned {} of {} into {}",
        count(Outcome::Cloned),
        names.len(),
        ports.folder
    );
    say(
        out,
        &format!("\n{} {}", theme.green(DONE), theme.bold(&done)),
    );
    Ok(())
}

pub fn chosen(ports: &Ports, wanted: &Wanted) -> Result<Vec<String>, String> {
    if !wanted.many() {
        return Ok(vec![wanted.pattern.clone()]);
    }
    let glob = Glob::new(&wanted.pattern)?;
    let mut names: Vec<String> = listed(ports, &wanted.owner)?
        .into_iter()
        .filter(|name| glob.matches(name))
        .collect();
    names.sort();
    match names.is_empty() {
        true => Err(tr!(
            "no repository of {} matches {}",
            wanted.owner,
            wanted.pattern
        )),
        false => Ok(names),
    }
}

fn listed(ports: &Ports, owner: &str) -> Result<Vec<String>, String> {
    let command = format!("gh repo list {owner} --limit {LISTED} --json name --jq '.[].name'");
    let output = ports.shell.run(&command, ports.folder, LIST_MS)?;
    if output.status != 0 {
        return Err(tr!(
            "gh could not list the repositories of {}: {}; install gh and sign in with gh auth login",
            owner,
            output.text.trim()
        ));
    }
    let lines = output.text.lines().map(str::trim);
    let names = lines.filter(|line| named(line).is_ok());
    Ok(names.map(str::to_string).collect())
}

fn one(ports: &Ports, owner: &str, name: &str, (theme, out): (&Theme, &mut dyn Write)) -> Outcome {
    let target = format!("{}/{name}", ports.folder.trim_end_matches('/'));
    if ports.files.exists(&target) {
        let skipped = tr!("{} already exists, skipped", target);
        say(out, &theme.dim(&format!("{SKIPPED} {skipped}")));
        return Outcome::Skipped;
    }
    let cloning = tr!("cloning {}/{}", owner, name);
    say(out, &theme.dim(&format!("{WORKING} {cloning}")));
    let command = format!("gh repo clone {owner}/{name}");
    let problem = match ports.shell.run(&command, ports.folder, CLONE_MS) {
        Ok(output) if output.status == 0 => {
            say(out, &format!("{} {name}", theme.green(DONE)));
            return Outcome::Cloned;
        }
        Ok(output) => last_line(&output.text),
        Err(problem) => problem,
    };
    let failed = tr!("could not clone {}: {}", name, problem);
    say(out, &theme.red(&format!("{FAILED} {failed}")));
    Outcome::Failed
}

fn last_line(text: &str) -> String {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.next_back().unwrap_or_default().to_string()
}

fn say(out: &mut dyn Write, line: &str) {
    let _ = writeln!(out, "{line}");
}

#[cfg(test)]
mod tests;
