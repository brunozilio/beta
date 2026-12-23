use crate::apart::{Apart, unfiltered};
use crate::git::{Worktree, git, integration, quiet};
use crate::machine::Programs;
use crate::returning::prompts::merging;
use crate::spent::unsent;
use crate::store::private_folder;
use std::path::Path;

pub struct Left<'a> {
    pub repo: &'a Path,
    pub at: &'a Path,
    pub stem: &'a str,
    pub round: u64,
    pub head: &'a str,
}

fn free(programs: &Programs, left: &Left) -> (String, u64) {
    let taken = |name: &str| {
        let kinds = ["refs/heads", "refs/remotes/origin"];
        kinds.iter().any(|kind| {
            let named = format!("{kind}/{name}");
            let asked = ["rev-parse", "--verify", "--quiet", &named];
            quiet(programs, left.repo, &asked).ok
        })
    };
    let mut round = left.round;
    loop {
        round += 1;
        let name = format!("{}-{round}", left.stem);
        if !taken(&name) {
            return (name, round);
        }
    }
}

fn joined(programs: &Programs, at: &Path, (branch, base): (&str, &str)) -> Result<(), String> {
    let under_way = ["rev-parse", "--verify", "--quiet", "MERGE_HEAD"];
    if quiet(programs, at, &under_way).ok {
        return Err(format!(
            "a merge is still under way in {}; finish it there before going on",
            at.display()
        ));
    }
    git(programs, at, &["checkout", "--quiet", "--detach"])?;
    let words = merging(base);
    if let Err(why) = git(programs, at, &["merge", "--quiet", "-m", &words, base]) {
        quiet(programs, at, &["merge", "--abort"]);
        return Err(why);
    }
    git(programs, at, &["checkout", "--quiet", "-b", branch]).map(|_| ())
}

fn switched(programs: &Programs, left: &Left, (branch, base): (&str, &str)) -> Result<(), String> {
    let apart = Apart::open(programs, left.at)?;
    let programs = &apart.programs;
    if unsent(programs, left.at, left.head) {
        joined(programs, left.at, (branch, base))?;
    } else {
        let fresh = ["checkout", "--quiet", "--no-track", "-b", branch, base];
        git(programs, left.at, &fresh)?;
    }
    apart.committed()
}

fn housed(at: &Path) -> Result<(), String> {
    at.parent().map_or(Ok(()), private_folder)
}

pub fn renewed(programs: &Programs, left: &Left) -> Result<(Worktree, u64), String> {
    programs.run(&["git", "fetch", "--quiet", "origin"], left.repo);
    let base = integration(programs, left.repo);
    let programs = &unfiltered(programs, left.repo);
    let (branch, round) = free(programs, left);
    let path = left.at.to_string_lossy().into_owned();
    if left.at.exists() {
        switched(programs, left, (&branch, &base))?;
    } else {
        housed(left.at)?;
        let fresh = ["worktree", "add", "--force", "--no-track", "-b"];
        let named = [branch.as_str(), &path, &base];
        git(programs, left.repo, &[&fresh[..], &named].concat())?;
    }
    Ok((Worktree { path, branch, base }, round))
}

pub fn restored(
    programs: &Programs,
    (repo, at): (&Path, &Path),
    branch: &str,
) -> Result<(), String> {
    housed(at)?;
    let programs = &unfiltered(programs, repo);
    let path = at.to_string_lossy();
    let asked = ["worktree", "add", "--force", &path, branch];
    git(programs, repo, &asked).map(|_| ())
}
