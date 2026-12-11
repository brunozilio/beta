use super::args::{Wanted, named};
use builtin::tools::glob::Glob;
use sdk::ports::{Files, Shell};
use std::io::Write;
use sys::tr;
use ui::theme::Theme;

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
mod tests {
    use super::*;
    use testkit::Memory;
    use ui::theme::Level;

    fn wanted(pattern: &str) -> Wanted {
        Wanted {
            owner: "brunozilio".into(),
            pattern: pattern.into(),
        }
    }

    fn cloned(memory: &Memory, pattern: &str) -> (Result<(), String>, String) {
        let ports = Ports {
            shell: memory,
            files: memory,
            folder: "/w",
        };
        let wanted = wanted(pattern);
        let mut out = Vec::new();
        let theme = Theme::new(Level::Plain);
        let result = chosen(&ports, &wanted)
            .and_then(|names| clone_all(&ports, &wanted.owner, &names, (&theme, &mut out)));
        (result, String::from_utf8(out).unwrap())
    }

    #[test]
    fn a_pattern_clones_every_listed_repository_it_matches_in_order() {
        let memory = Memory::default();
        memory.output(0, "big-workflow\nbeta\nbig-ai-providers\nsmall-big\n");
        let (result, said) = cloned(&memory, "big-*");
        assert_eq!(result, Ok(()));
        assert!(said.contains("✓ big-workflow"), "{said}");
        assert!(said.ends_with("✓ cloned 2 of 2 into /w\n"), "{said}");
        assert_eq!(
            memory.commands(),
            [
                "gh repo list brunozilio --limit 1000 --json name --jq '.[].name'",
                "gh repo clone brunozilio/big-ai-providers",
                "gh repo clone brunozilio/big-workflow",
            ]
        );
        assert!(memory.folders().iter().all(|folder| folder == "/w"));
    }

    #[test]
    fn a_name_without_wildcards_is_cloned_without_listing() {
        let memory = Memory::default();
        let (result, _) = cloned(&memory, "beta");
        assert_eq!(result, Ok(()));
        assert_eq!(memory.commands(), ["gh repo clone brunozilio/beta"]);
    }

    #[test]
    fn a_folder_that_exists_is_skipped() {
        let memory = Memory::default();
        memory.write("/w/big-a", "").unwrap();
        memory.output(0, "big-a\nbig-b\n");
        let (result, said) = cloned(&memory, "big-*");
        assert_eq!(result, Ok(()));
        assert!(said.contains("/w/big-a already exists, skipped"));
        assert_eq!(
            memory.commands().last().unwrap(),
            "gh repo clone brunozilio/big-b"
        );
    }

    #[test]
    fn nothing_matching_is_an_error_naming_the_pattern() {
        let memory = Memory::default();
        memory.output(0, "beta\n");
        let (result, _) = cloned(&memory, "big-*");
        assert_eq!(
            result,
            Err("no repository of brunozilio matches big-*".into())
        );
    }

    #[test]
    fn a_failed_listing_says_how_to_sign_in() {
        let memory = Memory::default();
        memory.output(1, "HTTP 401: Bad credentials\n");
        let refused = cloned(&memory, "big-*").0.unwrap_err();
        assert!(refused.contains("Bad credentials"));
        assert!(refused.contains("gh auth login"));
    }

    #[test]
    fn a_failed_clone_carries_on_and_counts_the_failures() {
        let memory = Memory::default();
        memory.output(0, "big-a\nbig-b\n");
        memory.output(128, "Cloning...\nfatal: repository not found\n");
        let (result, said) = cloned(&memory, "big-*");
        assert_eq!(result, Err("1 of 2 repositories failed to clone".into()));
        assert!(said.contains("could not clone big-a: fatal: repository not found"));
        assert_eq!(memory.commands().len(), 3);
    }

    #[test]
    fn listed_lines_that_are_not_names_never_reach_the_shell() {
        let memory = Memory::default();
        memory.output(0, "warning: something\nbig-$(rm -rf ~)\nbig-ok\n");
        let (result, _) = cloned(&memory, "big-*");
        assert_eq!(result, Ok(()));
        assert_eq!(
            memory.commands().last().unwrap(),
            "gh repo clone brunozilio/big-ok"
        );
        assert_eq!(memory.commands().len(), 2);
    }
}
