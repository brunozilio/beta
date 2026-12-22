use super::super::testing::{Held, attempt};
use super::Publishing;
use sdk::ports::Files;

const MARK: &str = "/home/board/reviewed/task-1";

fn asks(held: &Held) -> bool {
    let guard = Publishing::new(MARK.to_string());
    guard.confirm(&held.get()).is_some()
}

fn command(tool: &str, command: &str) -> Held {
    let args = json::Value::Object(vec![(
        "command".to_string(),
        json::Value::String(command.to_string()),
    )]);
    attempt(tool, &args.to_json(), &[])
}

#[test]
fn whatever_would_publish_the_work_before_its_review_is_asked_first() {
    for line in [
        "git push",
        "cd api && git push -u origin HEAD",
        "git -C api push",
        "git --git-dir api/.git --work-tree api push",
        "git -c alias.p=push p",
        "make test\ngit push origin task/x\necho done",
        "sh -c 'cd api; git push'",
        "echo $(git push 2>&1)",
        "GIT_SSH_COMMAND=x git push",
        "timeout 60 git push",
        "find . -maxdepth 1 -exec git -C {} push ;",
        "git subtree push --prefix=a origin b",
        "git send-pack origin HEAD",
        "gh pr create --fill",
        "gh pr new --fill",
        "gh -R o/r pr create -t x",
        "gh pr --repo o/r merge 7 --squash",
        "gh api repos/o/r/pulls -f title=x -f head=b -f base=main",
        "gh api -X PUT /repos/o/r/pulls/7/merge",
        "gh api --method POST 'repos/{owner}/{repo}/git/refs' --input x.json",
        "gh api graphql -f query='mutation { createPullRequest(input: {}) { clientMutationId } }'",
    ] {
        assert!(asks(&command("Bash", line)), "{line}");
    }
    assert!(asks(&command("Monitor", "git push && sleep 1")));
}

#[test]
fn nothing_else_gains_a_question() {
    for line in [
        "git status",
        "git commit -m 'explain git push'",
        "echo 'git push'",
        "grep -rn 'gh pr create' .",
        "git push --dry-run",
        "git log origin/push",
        "git stash push",
        "git fetch origin",
        "gh pr view 7",
        "gh pr list --search create",
        "gh pr checks",
        "gh issue create -t x",
        "gh api repos/o/r/pulls",
        "gh api -X GET repos/o/r/pulls -f state=open",
        "gh api -X POST repos/o/r/issues/7/comments -f body=x",
        "gh api graphql -f query='{ viewer { login } }'",
        "npm run push-notes",
    ] {
        assert!(!asks(&command("Bash", line)), "{line}");
    }
    assert!(!asks(&command("Write", "git push")));
}

#[test]
fn a_github_connector_is_asked_the_same() {
    let call = |tool: &str| {
        attempt(
            "ConnectorCall",
            &format!(r#"{{"service":"github","tool":"{tool}","arguments":"{{}}"}}"#),
            &[],
        )
    };
    for tool in ["create_pull_request", "merge_pull_request", "push_files"] {
        assert!(asks(&call(tool)), "{tool}");
    }
    assert!(!asks(&call("list_pull_requests")) && !asks(&call("create_issue")));
    let post = |path: &str| {
        attempt(
            "ConnectorPost",
            &format!(r#"{{"service":"github","path":"{path}","body":"{{}}"}}"#),
            &[],
        )
    };
    assert!(asks(&post("/repos/o/r/pulls")) && asks(&post("/repos/o/r/merges")));
    assert!(!asks(&post("/repos/o/r/issues")) && !asks(&post("/rest/api/2/issue")));
}

#[test]
fn once_the_review_ended_or_there_is_a_pull_request_it_asks_nothing() {
    let push = command("Bash", "git push");
    assert!(asks(&push));
    push.files().write(MARK, "").unwrap();
    assert!(!asks(&push));
}
