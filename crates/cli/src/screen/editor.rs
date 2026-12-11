use super::{Screen, lock};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use sys::tr;

const TERMINAL: [&str; 11] = [
    "vi", "vim", "nvim", "nano", "pico", "emacs", "micro", "hx", "helix", "kak", "ed",
];
const WAITS: [&str; 2] = ["-w", "--wait"];
const IDES: [&str; 2] = ["code", "cursor"];

fn window(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn named(text: &str) -> Option<Vec<String>> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let program = words.first()?;
    let base = program.rsplit('/').next().unwrap_or(program);
    if TERMINAL.contains(&base) {
        return None;
    }
    let kept = words.into_iter().filter(|word| !WAITS.contains(word));
    Some(kept.map(str::to_string).collect())
}

fn chosen(
    var: &dyn Fn(&str) -> Option<String>,
    found: &dyn Fn(&str) -> bool,
    macos: bool,
) -> Option<Vec<String>> {
    let set = ["VISUAL", "EDITOR"].into_iter().filter_map(var);
    if let Some(words) = set.filter_map(|text| named(&text)).next() {
        return Some(words);
    }
    if var("TERM_PROGRAM").as_deref() == Some("vscode") {
        let ide = match var("CURSOR_TRACE_ID") {
            Some(_) => "cursor",
            None => "code",
        };
        if found(ide) {
            return Some(window(&[ide]));
        }
    }
    if let Some(ide) = IDES.iter().find(|ide| found(ide)) {
        return Some(window(&[ide]));
    }
    match (macos, found("xdg-open")) {
        (true, _) => Some(window(&["open", "-t"])),
        (false, true) => Some(window(&["xdg-open"])),
        (false, false) => None,
    }
}

fn on_path(program: &str) -> bool {
    let paths = std::env::var("PATH").unwrap_or_default();
    paths
        .split(':')
        .filter(|folder| !folder.is_empty())
        .any(|folder| Path::new(folder).join(program).is_file())
}

fn opener() -> &'static str {
    if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    }
}

impl<W: Write + Send + 'static> Screen<W> {
    pub(super) fn edit_file(&self, path: &str) -> Result<String, String> {
        if lock(&self.commanding).is_some() {
            return Err(tr!(
                "a phone cannot open an editor; open {} on the computer",
                path
            ));
        }
        let var = |name: &str| std::env::var(name).ok();
        let words = chosen(&var, &on_path, cfg!(target_os = "macos"));
        let words = words.ok_or_else(|| {
            tr!(
                "no code editor found to open {}; install VS Code or set $VISUAL to one",
                path
            )
        })?;
        let Some((program, args)) = words.split_first() else {
            return Ok(String::new());
        };
        Command::new(program)
            .args(args)
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|problem| tr!("cannot open {} with {}: {}", path, program, problem))?;
        Ok(program.clone())
    }

    pub(super) fn open_folder(&self, folder: &str) -> Result<(), String> {
        if lock(&self.commanding).is_some() {
            return Err(tr!(
                "a phone cannot open a folder; open {} on the computer",
                folder
            ));
        }
        let status = Command::new(opener()).arg(folder).status();
        match status {
            Ok(done) if done.success() => Ok(()),
            _ => Err(tr!("cannot open the folder {}", folder)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::chosen;

    fn words(list: &[&str]) -> Option<Vec<String>> {
        Some(list.iter().map(|each| each.to_string()).collect())
    }

    fn pick(vars: &[(&str, &str)], installed: &[&str], macos: bool) -> Option<Vec<String>> {
        let var = |name: &str| {
            let found = vars.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| value.to_string())
        };
        let found = |program: &str| installed.contains(&program);
        chosen(&var, &found, macos)
    }

    #[test]
    fn the_visual_editor_wins_then_the_editor_and_a_window_editor_never_waits() {
        let both = [("VISUAL", "code -w"), ("EDITOR", "zed")];
        assert_eq!(pick(&both, &[], true), words(&["code"]));
        let editor = [("VISUAL", " "), ("EDITOR", "subl --wait -n")];
        assert_eq!(pick(&editor, &[], true), words(&["subl", "-n"]));
    }

    #[test]
    fn a_terminal_editor_is_never_used_even_when_it_is_set() {
        let vim = [("VISUAL", "/usr/bin/vim"), ("EDITOR", "nano")];
        assert_eq!(pick(&vim, &["code"], true), words(&["code"]));
        assert_eq!(pick(&vim, &[], true), words(&["open", "-t"]));
        assert_eq!(pick(&[("EDITOR", "vi")], &[], false), None);
    }

    #[test]
    fn inside_a_code_editor_the_file_opens_there() {
        let vscode = [("TERM_PROGRAM", "vscode")];
        assert_eq!(pick(&vscode, &["code", "cursor"], true), words(&["code"]));
        let cursor = [("TERM_PROGRAM", "vscode"), ("CURSOR_TRACE_ID", "x")];
        assert_eq!(pick(&cursor, &["code", "cursor"], true), words(&["cursor"]));
    }

    #[test]
    fn without_a_choice_an_installed_code_editor_then_the_system_text_editor() {
        assert_eq!(pick(&[], &["cursor"], true), words(&["cursor"]));
        assert_eq!(pick(&[], &[], true), words(&["open", "-t"]));
        assert_eq!(pick(&[], &["xdg-open"], false), words(&["xdg-open"]));
        assert_eq!(pick(&[], &[], false), None);
    }
}
