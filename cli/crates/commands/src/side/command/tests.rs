use super::{asked, command_of};

#[test]
fn a_command_is_one_line_without_fences_quotes_or_a_prompt_sign() {
    assert_eq!(
        command_of("```sh\ncurl -s ifconfig.me\n```").as_deref(),
        Some("curl -s ifconfig.me")
    );
    assert_eq!(
        command_of("`!curl ifconfig.me`").as_deref(),
        Some("curl ifconfig.me")
    );
    assert_eq!(
        command_of("$ ls -la | grep \"x\"").as_deref(),
        Some("ls -la | grep \"x\"")
    );
    assert_eq!(command_of(""), None);
    assert_eq!(command_of("cd src\nls"), None);
    assert_eq!(command_of(&"a".repeat(501)), None);
}

#[test]
fn the_previous_command_goes_before_the_request_only_when_there_is_one() {
    assert_eq!(
        asked("macos aarch64", None, "my ip"),
        "<platform>macos aarch64</platform>\n<request>my ip</request>"
    );
    assert_eq!(
        asked("linux x86_64", Some("curl ifconfig.me"), "plain"),
        "<platform>linux x86_64</platform>\n<previous>curl ifconfig.me</previous>\n<request>plain</request>"
    );
}
