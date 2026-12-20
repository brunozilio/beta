use super::kind;

#[test]
fn a_line_is_a_prompt_a_command_or_a_shell_and_only_a_plain_command_name_is_told() {
    assert_eq!(kind("fix the login"), ("prompt", ""));
    assert_eq!(kind(" !cat .env"), ("shell", ""));
    assert_eq!(kind("/tools add jira TOKEN"), ("command", "tools"));
    assert_eq!(kind("/etc/passwd"), ("command", ""));
    assert_eq!(kind("/"), ("command", ""));
    assert_eq!(kind(&format!("/{}", "a".repeat(41))), ("command", ""));
}
