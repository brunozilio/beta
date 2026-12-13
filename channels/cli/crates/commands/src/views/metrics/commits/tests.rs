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
