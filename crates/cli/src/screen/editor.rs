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

#[derive(Debug, PartialEq, Eq)]
struct Editor {
    words: Vec<String>,
    terminal: bool,
}

impl Editor {
    fn named(words: Vec<String>) -> Editor {
        let program = words.first().map(String::as_str).unwrap_or_default();
        let base = program.rsplit('/').next().unwrap_or(program);
        if TERMINAL.contains(&base) {
            return Editor {
                words,
                terminal: true,
            };
        }
        let kept = words
            .into_iter()
            .filter(|word| !WAITS.contains(&word.as_str()))
            .collect();
        Editor {
            words: kept,
            terminal: false,
        }
    }

    fn window(words: &[&str]) -> Editor {
        Editor {
            words: words.iter().map(|word| word.to_string()).collect(),
            terminal: false,
        }
    }
}

fn chosen(
    var: &dyn Fn(&str) -> Option<String>,
    found: &dyn Fn(&str) -> bool,
    macos: bool,
) -> Editor {
    for name in ["VISUAL", "EDITOR"] {
        let words: Vec<String> = var(name)
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if !words.is_empty() {
            return Editor::named(words);
        }
    }
    if var("TERM_PROGRAM").as_deref() == Some("vscode") {
        let ide = match var("CURSOR_TRACE_ID") {
            Some(_) => "cursor",
            None => "code",
        };
        if found(ide) {
            return Editor::window(&[ide]);
        }
    }
    if let Some(ide) = IDES.iter().find(|ide| found(ide)) {
        return Editor::window(&[ide]);
    }
    match (macos, found("xdg-open")) {
        (true, _) => Editor::window(&["open", "-t"]),
        (false, true) => Editor::window(&["xdg-open"]),
        (false, false) => Editor::named(vec!["vi".to_string()]),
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
        let editor = chosen(&var, &on_path, cfg!(target_os = "macos"));
        let Some((program, args)) = editor.words.split_first() else {
            return Ok(String::new());
        };
        let mut command = Command::new(program);
        command.args(args).arg(path);
        let ran = match editor.terminal {
            true => {
                let mut ran = Ok(());
                lock(&self.ui).hand_over(&mut || {
                    ran = command.status().map(|_| ());
                })?;
                ran
            }
            false => command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map(|_| ()),
        };
        ran.map_err(|problem| tr!("cannot open {} with {}: {}", path, program, problem))?;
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
    use super::{Editor, chosen};

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|each| each.to_string()).collect()
    }

    fn pick(vars: &[(&str, &str)], installed: &[&str], macos: bool) -> Editor {
        let var = |name: &str| {
            let found = vars.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| value.to_string())
        };
        let found = |program: &str| installed.contains(&program);
        chosen(&var, &found, macos)
    }

    #[test]
    fn the_visual_editor_wins_then_the_editor_and_a_window_editor_never_waits() {
        let both = [("VISUAL", "code -w"), ("EDITOR", "nano")];
        assert_eq!(pick(&both, &[], true).words, words(&["code"]));
        assert!(!pick(&both, &[], true).terminal);
        let blank = [("VISUAL", " "), ("EDITOR", "/usr/bin/nvim -u NONE")];
        let terminal = pick(&blank, &[], true);
        assert_eq!(terminal.words, words(&["/usr/bin/nvim", "-u", "NONE"]));
        assert!(terminal.terminal);
    }

    #[test]
    fn inside_a_code_editor_the_file_opens_there() {
        let vscode = [("TERM_PROGRAM", "vscode")];
        assert_eq!(
            pick(&vscode, &["code", "cursor"], true).words,
            words(&["code"])
        );
        let cursor = [("TERM_PROGRAM", "vscode"), ("CURSOR_TRACE_ID", "x")];
        assert_eq!(
            pick(&cursor, &["code", "cursor"], true).words,
            words(&["cursor"])
        );
    }

    #[test]
    fn without_a_choice_an_installed_code_editor_then_the_system_text_editor_then_vi() {
        assert_eq!(pick(&[], &["cursor"], true).words, words(&["cursor"]));
        assert_eq!(pick(&[], &[], true).words, words(&["open", "-t"]));
        assert_eq!(pick(&[], &["xdg-open"], false).words, words(&["xdg-open"]));
        let last = pick(&[], &[], false);
        assert_eq!((last.words, last.terminal), (words(&["vi"]), true));
    }
}
