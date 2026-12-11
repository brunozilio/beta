use super::{Screen, lock};
use std::io::Write;
use std::process::Command;
use sys::tr;

const FALLBACK: &str = "vi";

fn chosen(visual: Option<String>, editor: Option<String>) -> Vec<String> {
    let named = [visual, editor].into_iter().flatten();
    let found = named
        .map(|text| {
            text.split_whitespace()
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .find(|words| !words.is_empty());
    found.unwrap_or_else(|| vec![FALLBACK.to_string()])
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
        let words = chosen(std::env::var("VISUAL").ok(), std::env::var("EDITOR").ok());
        let Some((program, args)) = words.split_first() else {
            return Ok(String::new());
        };
        let mut ran = Ok(());
        lock(&self.ui).hand_over(&mut || {
            ran = Command::new(program)
                .args(args)
                .arg(path)
                .status()
                .map(|_| ())
                .map_err(|problem| problem.to_string());
        })?;
        ran.map_err(|problem| {
            tr!("cannot open {} with {}: {}", path, program, problem).to_string()
        })?;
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

    #[test]
    fn the_visual_editor_wins_then_the_editor_then_vi_and_arguments_are_kept() {
        let words = |list: &[&str]| list.iter().map(|each| each.to_string()).collect::<Vec<_>>();
        assert_eq!(
            chosen(Some("code -w".into()), Some("nano".into())),
            words(&["code", "-w"])
        );
        assert_eq!(
            chosen(Some(" ".into()), Some("nano".into())),
            words(&["nano"])
        );
        assert_eq!(chosen(None, None), words(&["vi"]));
    }
}
