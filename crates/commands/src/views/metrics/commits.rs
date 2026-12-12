use super::git::{Git, hex, quoted};
use harness::metrics::Commit;

const MOST: usize = 40;
const REWORK_SECONDS: i64 = 14 * 86_400;
const LATER: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Commits {
    pub made: usize,
    pub found: usize,
    pub reverted: usize,
    pub reworked: usize,
    pub added: u64,
    pub removed: u64,
}

struct Examined {
    reverted: bool,
    reworked: bool,
    added: u64,
    removed: u64,
}

pub fn unique(made: &[Commit]) -> Vec<&Commit> {
    let mut kept: Vec<&Commit> = Vec::new();
    for commit in made.iter().filter(|commit| hex(&commit.sha)) {
        if !kept.iter().any(|known| known.sha == commit.sha) {
            kept.push(commit);
        }
    }
    kept
}

pub fn signed(git: &Git, made: &[Commit], since: Option<i64>) -> Vec<Commit> {
    let mut folders = git.repositories();
    for commit in made {
        let folder = git.folder(&commit.folder);
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    let after = since.map_or(String::new(), |seconds| format!(" --since=@{seconds}"));
    let trailer = quoted(&sys::brand::trailer());
    let log = format!("git log --all -F --format=%H{after} --grep={trailer}");
    let mut found = Vec::new();
    for folder in folders {
        let listed = git.run(&folder, &log).unwrap_or_default();
        let shas = listed.lines().rev().map(str::trim).filter(|sha| hex(sha));
        found.extend(shas.map(|sha| Commit {
            folder: folder.clone(),
            sha: sha.to_string(),
        }));
    }
    found
}

pub fn examine(git: &Git, made: &[Commit]) -> Commits {
    let unique = unique(made);
    let agent: Vec<&str> = unique.iter().map(|commit| commit.sha.as_str()).collect();
    let mut commits = Commits {
        made: unique.len(),
        ..Commits::default()
    };
    let recent = unique.iter().skip(unique.len().saturating_sub(MOST));
    for examined in recent.filter_map(|commit| one(git, commit, &agent)) {
        commits.found += 1;
        commits.reverted += usize::from(examined.reverted);
        commits.reworked += usize::from(examined.reworked);
        commits.added += examined.added;
        commits.removed += examined.removed;
    }
    commits
}

fn one(git: &Git, commit: &Commit, agent: &[&str]) -> Option<Examined> {
    let folder = git.folder(&commit.folder);
    let shown = format!("git show -s --format=%H%x09%ct {}", commit.sha);
    let head = git.run(&folder, &shown).ok()?;
    let (full, at) = head.trim().split_once('\t')?;
    let at: i64 = at.trim().parse().ok()?;
    if !hex(full) {
        return None;
    }
    let grep = format!("git log --all --format=%H --grep={}", quoted(full));
    let reverts = git.run(&folder, &grep).unwrap_or_default();
    let numstat = format!("git show --numstat --format= {full}");
    let stat = git.run(&folder, &numstat).unwrap_or_default();
    let (added, removed, files) = counted(&stat);
    let reworked = !files.is_empty() && {
        let paths: Vec<String> = files.iter().map(|path| quoted(path)).collect();
        let log = format!(
            "git log --all --max-count={LATER} --format=%H%x09%ct%x09%s -- {}",
            paths.join(" ")
        );
        fixed_later(&git.run(&folder, &log).unwrap_or_default(), at, agent)
    };
    Some(Examined {
        reverted: !reverts.trim().is_empty(),
        reworked,
        added,
        removed,
    })
}

fn counted(stat: &str) -> (u64, u64, Vec<String>) {
    let (mut added, mut removed, mut files) = (0, 0, Vec::new());
    for line in stat.lines() {
        let mut columns = line.splitn(3, '\t');
        let (Some(more), Some(less), Some(path)) = (columns.next(), columns.next(), columns.next())
        else {
            continue;
        };
        added += more.parse::<u64>().unwrap_or(0);
        removed += less.parse::<u64>().unwrap_or(0);
        files.push(path.to_string());
    }
    (added, removed, files)
}

fn fixed_later(log: &str, at: i64, agent: &[&str]) -> bool {
    log.lines().any(|line| {
        let mut columns = line.splitn(3, '\t');
        let (Some(hash), Some(when), Some(subject)) =
            (columns.next(), columns.next(), columns.next())
        else {
            return false;
        };
        let when: i64 = when.trim().parse().unwrap_or(0);
        let theirs = !agent.iter().any(|sha| hash.starts_with(sha));
        let window = when > at && when <= at + REWORK_SECONDS;
        theirs && window && subject.trim().to_lowercase().starts_with("fix")
    })
}

#[cfg(test)]
mod tests {
    use super::{Git, examine, signed};
    use harness::metrics::Commit;
    use sdk::ports::Files;
    use testkit::Memory;

    fn commit(sha: &str) -> Commit {
        Commit {
            folder: "/w".to_string(),
            sha: sha.to_string(),
        }
    }

    #[test]
    fn a_reverted_and_reworked_commit_and_its_lines_are_counted() {
        let disk = Memory::default();
        disk.write("/w", "").unwrap();
        disk.output(0, "abc1234ffff\t1000\n");
        disk.output(0, "def5678 Revert \"x\"\n");
        disk.output(0, "10\t2\tsrc/a.rs\n-\t-\tlogo.png\n");
        disk.output(
            0,
            "9999\t1500\tfix: a typo the agent left\nabc1234\t1600\tfix: mine\n",
        );
        let git = Git {
            shell: &disk,
            files: &disk,
            root: "/w",
        };
        let made = [commit("abc1234"), commit("abc1234"), commit("bad;rm")];
        let commits = examine(&git, &made);
        assert_eq!((commits.made, commits.found), (1, 1));
        assert_eq!((commits.reverted, commits.reworked), (1, 1));
        assert_eq!((commits.added, commits.removed), (10, 2));
        let ran = disk.commands();
        assert!(ran[3].ends_with("-- 'src/a.rs' 'logo.png'"), "{}", ran[3]);
    }

    #[test]
    fn a_commit_git_no_longer_knows_is_left_out() {
        let disk = Memory::default();
        disk.output(128, "fatal: bad object abc1234");
        let git = Git {
            shell: &disk,
            files: &disk,
            root: "/w",
        };
        let commits = examine(&git, &[commit("abc1234")]);
        assert_eq!((commits.made, commits.found), (1, 0));
    }

    #[test]
    fn the_commits_that_name_the_agent_as_coauthor_are_its_own() {
        let disk = Memory::default();
        disk.write("/w/api/.git", "").unwrap();
        disk.output(0, "bbbbbbb\naaaaaaa\nnot-a-sha\n");
        disk.output(0, "ccccccc\n");
        let git = Git {
            shell: &disk,
            files: &disk,
            root: "/w",
        };
        let found = signed(&git, &[commit("abc1234")], Some(100));
        let shas: Vec<&str> = found.iter().map(|commit| commit.sha.as_str()).collect();
        assert_eq!(shas, vec!["aaaaaaa", "bbbbbbb", "ccccccc"]);
        assert_eq!(found[0].folder, "/w/api");
        let trailer = sys::brand::trailer();
        assert_eq!(
            disk.commands()[0],
            format!("git log --all -F --format=%H --since=@100 --grep='{trailer}'")
        );
    }
}
