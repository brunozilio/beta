use crate::hooks::guardrails::moves::pieces;
use crate::hooks::guardrails::secrets::lexer::{LOOSE, Token, tokens};
use crate::hooks::guardrails::workspace::{resolve, within};
use sdk::ports::Files;
use std::path::Path;

pub(super) struct Task {
    folders: Vec<String>,
}

fn folder(home: &str, path: &str) -> Option<String> {
    let found = toolbox::tasks::holding(Path::new(home), Path::new(path))?;
    Some(found.to_string_lossy().into_owned())
}

pub(super) fn landed(files: &dyn Files, path: &str) -> String {
    let mut place = "/".to_string();
    for part in path.split('/') {
        place = match part {
            "" | "." => place,
            ".." => resolve(&place, ".."),
            name => resolve(&files.real(&resolve(&place, name)), ""),
        };
    }
    place
}

pub(super) fn words(command: &str) -> Vec<String> {
    let home = command.replace("${HOME}", "~").replace("$HOME", "~");
    let mut found: Vec<String> = Vec::new();
    for token in tokens(&home) {
        let Token::Word(word) = token else {
            continue;
        };
        for piece in pieces(&word) {
            let known = piece.split(LOOSE).next().unwrap_or_default();
            if !known.is_empty() && !found.iter().any(|each| each == known) {
                found.push(known.to_string());
            }
        }
    }
    found
}

impl Task {
    pub(super) fn of(files: &dyn Files, homes: &[String; 2], root: &str) -> Option<Task> {
        let [_, real] = homes;
        let own = folder(real, &resolve(&files.real(root), ""))?;
        let inside = own.strip_prefix(real.as_str())?;
        let folders = homes.iter().map(|home| format!("{home}{inside}")).collect();
        Some(Task { folders })
    }

    pub(super) fn holds(&self, path: &str) -> bool {
        self.folders.iter().any(|folder| within(folder, path))
    }
}
