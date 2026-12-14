use super::credential;

fn label(text: &str) -> Option<&'static str> {
    credential(text).map(|found| found.label)
}

#[test]
fn tokens_with_a_known_prefix_and_a_random_body_are_found() {
    let cases = [
        (
            "aws_access_key_id = AKIA2E0A8F3B244C9986",
            "AWS access key id",
        ),
        (
            "GITHUB_TOKEN=ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH",
            "GitHub token",
        ),
        (
            "key: sk-ant-api03-9fK2mQ7vX1zR4tB8nL6wY3",
            "Anthropic API key",
        ),
        ("Bearer xoxb-1234-5678-9aBcDeFgHiJk", "Slack token"),
        ("stripe sk_live_51Hq8ZkL2m9Xv4Rt7", "Stripe live key"),
    ];
    for (text, expected) in cases {
        assert_eq!(label(text), Some(expected), "{text}");
    }
}

#[test]
fn test_credentials_and_placeholders_are_not_credentials() {
    for text in [
        "docker run -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=123 postgres",
        "postgres://postgres:123@localhost:5432/app",
        "AKIAIOSFODNN7EXAMPLE",
        "ghp_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
        "sk_test_51Hq8ZkL2m9Xv4Rt7aB",
        "GITHUB_TOKEN=ghp_YOUR_TOKEN_HERE_1234567890abcdefghij",
        "ghp_111111111111111111111111111111111111",
        "-----BEGIN PRIVATE KEY-----\n...\n-----END PRIVATE KEY-----",
    ] {
        assert_eq!(label(text), None, "{text}");
    }
}

#[test]
fn ordinary_text_with_similar_words_passes() {
    for text in [
        "commit 3f9a2b7c1d8e4f6a0b5c9d2e7f1a3b8c4d6e0f2a",
        "id 550e8400-e29b-41d4-a716-446655440000",
        "use the AKIA prefix to tell an access key",
        "run hf_transfer before the download",
        "the sk-learn style of naming",
    ] {
        assert_eq!(label(text), None, "{text}");
    }
}

#[test]
fn a_private_key_block_is_found_and_shown_by_its_header_only() {
    let text = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW\n-----END OPENSSH PRIVATE KEY-----";
    let found = credential(text).unwrap();
    assert_eq!(found.label, "private key");
    assert_eq!(found.shown, "-----BEGIN OPENSSH PRIVATE KEY-----");
}

#[test]
fn the_shown_form_keeps_only_the_prefix_and_the_length() {
    let found = credential("ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH").unwrap();
    assert_eq!(found.shown, "ghp_… (40 characters)");
}
