//! What the sidebar and the diff panel read from git.

use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: String,
    pub branch: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Added,
    Removed,
    Hunk,
    Same,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub path: String,
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<(Line, String)>,
}

fn git(folder: &str, args: &[&str]) -> Result<String, String> {
    let ran = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .output()
        .map_err(|error| format!("git: {error}"))?;
    match ran.status.success() {
        true => Ok(String::from_utf8_lossy(&ran.stdout).into_owned()),
        false => Err(String::from_utf8_lossy(&ran.stderr).trim().to_string()),
    }
}

pub fn worktrees(repository: &str) -> Vec<Worktree> {
    git(repository, &["worktree", "list", "--porcelain"])
        .map(|listed| parse_worktrees(&listed))
        .unwrap_or_default()
}

pub fn parse_worktrees(listed: &str) -> Vec<Worktree> {
    listed
        .split("\n\n")
        .filter_map(|block| {
            let path = block
                .lines()
                .find_map(|line| line.strip_prefix("worktree "))?;
            let branch = block
                .lines()
                .find_map(|line| line.strip_prefix("branch refs/heads/"))
                .unwrap_or("(detached)");
            Some(Worktree {
                path: path.to_string(),
                branch: branch.to_string(),
            })
        })
        .collect()
}

/// The files a mention can name: tracked and new, without the ignored ones.
pub fn files(folder: &str) -> Vec<String> {
    git(
        folder,
        &["ls-files", "--cached", "--others", "--exclude-standard"],
    )
    .map(|listed| listed.lines().map(str::to_string).collect())
    .unwrap_or_default()
}

pub fn branch(folder: &str) -> String {
    git(folder, &["branch", "--show-current"])
        .map(|name| name.trim().to_string())
        .unwrap_or_default()
}

/// The changes of the working tree against HEAD, new files included.
pub fn diff(folder: &str) -> Result<Vec<Changed>, String> {
    let mut files = parse_diff(&git(
        folder,
        &["diff", "HEAD", "--no-color", "--no-ext-diff"],
    )?);
    let untracked = git(folder, &["ls-files", "--others", "--exclude-standard"])?;
    files.extend(untracked.lines().map(|path| fresh(folder, path)));
    Ok(files)
}

fn fresh(folder: &str, path: &str) -> Changed {
    let text = std::fs::read_to_string(format!("{folder}/{path}")).unwrap_or_default();
    let lines: Vec<(Line, String)> = text
        .lines()
        .map(|line| (Line::Added, format!("+{line}")))
        .collect();
    Changed {
        path: path.to_string(),
        added: lines.len(),
        removed: 0,
        lines,
    }
}

pub fn parse_diff(text: &str) -> Vec<Changed> {
    let mut files: Vec<Changed> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let path = rest.rsplit(" b/").next().unwrap_or(rest).to_string();
            files.push(Changed {
                path,
                added: 0,
                removed: 0,
                lines: Vec::new(),
            });
            continue;
        }
        let Some(file) = files.last_mut() else {
            continue;
        };
        let kind = match line.chars().next() {
            Some('@') if line.starts_with("@@") => Line::Hunk,
            Some('+') if !line.starts_with("+++") => Line::Added,
            Some('-') if !line.starts_with("---") => Line::Removed,
            Some(' ') => Line::Same,
            _ => continue,
        };
        match kind {
            Line::Added => file.added += 1,
            Line::Removed => file.removed += 1,
            _ => {}
        }
        file.lines.push((kind, line.to_string()));
    }
    files
}

/// The lines of a file's diff in two columns, before and after: a run of
/// removed lines is paired with the run of added lines that follows it.
/// One row of a diff in two columns: before and after.
pub type Paired = (Option<(Line, String)>, Option<(Line, String)>);

pub fn side_by_side(lines: &[(Line, String)]) -> Vec<Paired> {
    let mut rows = Vec::new();
    let mut removed: Vec<(Line, String)> = Vec::new();
    let mut added: Vec<(Line, String)> = Vec::new();
    let flush =
        |rows: &mut Vec<_>, removed: &mut Vec<(Line, String)>, added: &mut Vec<(Line, String)>| {
            let count = removed.len().max(added.len());
            let mut left = removed.drain(..);
            let mut right = added.drain(..);
            for _ in 0..count {
                rows.push((left.next(), right.next()));
            }
        };
    for (kind, line) in lines {
        let text = line.get(1..).unwrap_or_default().to_string();
        match kind {
            Line::Removed => {
                if !added.is_empty() {
                    flush(&mut rows, &mut removed, &mut added);
                }
                removed.push((Line::Removed, text));
            }
            Line::Added => added.push((Line::Added, text)),
            Line::Same | Line::Hunk => {
                flush(&mut rows, &mut removed, &mut added);
                let shown = if *kind == Line::Hunk {
                    line.clone()
                } else {
                    text
                };
                rows.push((Some((*kind, shown.clone())), Some((*kind, shown))));
            }
        }
    }
    flush(&mut rows, &mut removed, &mut added);
    rows
}

#[cfg(test)]
mod tests;
