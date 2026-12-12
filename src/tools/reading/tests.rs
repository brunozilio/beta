use super::reads_only;

#[test]
fn a_plain_command_that_only_reads_logs_metrics_deploys_or_history_reads_only() {
    for command in [
        "aws logs filter-log-events --log-group-name /ecs/pay-api --start-time 1700000000000 --filter-pattern \"ERROR\"",
        "aws logs start-query --log-group-name /ecs/pay-api --query-string 'fields @message'",
        "aws cloudwatch get-metric-data --metric-data-queries file://queries.json --output json",
        "aws ecs describe-services --cluster prod --services pay-api",
        "gh pr list --state merged --search \"merged:>=2026-12-01\"",
        "gh run view 123 --log",
        "git log --oneline -20",
        "git show 1a2b3c --stat",
        "git grep -n worktree src",
        "gh api repos/owner/repo/code-scanning/alerts/1",
        "gh api repos/owner/repo/pulls --paginate --jq '.[].title'",
        "aws logs start-query --log-group-name /ecs/pay-api --query-string 'fields @message | filter level = \"ERROR\"'",
        "aws logs filter-log-events --log-group-name /ecs/pay-api --filter-pattern '{ $.level = \"ERROR\" }'",
    ] {
        assert!(reads_only(command), "{command}");
    }
}

#[test]
fn anything_that_could_change_reveal_a_secret_or_chain_another_command_does_not() {
    for command in [
        "aws secretsmanager get-secret-value --secret-id pay",
        "aws ssm get-parameter --name /pay/db --with-decryption",
        "aws ecs update-service --cluster prod --service pay-api",
        "aws ecs describe-task-definition --task-definition pay",
        "aws logs filter-log-events --endpoint-url http://example.com",
        "aws logs filter-log-events > out.txt",
        "git log; rm -rf .",
        "git log | sh",
        "git diff --output=src/main.rs",
        "git diff --output src/main.rs",
        "git grep -Ovim x",
        "git grep --open-files-in-pager=vim x",
        "git diff --ext-diff",
        "git push",
        "git log $(rm x)",
        "git log `rm x`",
        "git log\nrm -rf .",
        "git log && rm -rf .",
        "git log < /etc/passwd",
        "gh api repos/x/y/pulls -X POST",
        "gh api repos/x/y/pulls -XPOST",
        "gh api repos/x/y/pulls --method=PATCH",
        "gh api repos/x/y/issues -f title=x",
        "gh api repos/x/y/issues -F body=@file",
        "gh api repos/x/y/issues --raw-field title=x",
        "gh api repos/x/y/issues --input body.json",
        "gh api repos/x/y/issues -H 'X-HTTP-Method-Override: DELETE'",
        "gh api graphql -f query='mutation { x }'",
        "gh api",
        "gh pr merge 12",
        "gh pr view 12 --web",
        "rm -rf /",
        "",
    ] {
        assert!(!reads_only(command), "{command}");
    }
}
