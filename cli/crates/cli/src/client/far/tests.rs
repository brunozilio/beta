use super::{Asked, asked};

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn a_server_is_named_with_its_folder_key_and_session() {
    let full = asked(&words("on -i /k me@there work --resume s1"));
    let wanted = Asked {
        destination: "me@there".into(),
        identity: Some("/k".into()),
        folder: "work".into(),
        resume: "s1".into(),
    };
    assert_eq!(full, Ok(Some(wanted)));
    assert_eq!(asked(&words("once")), Ok(None));
    assert_eq!(asked(&[]), Ok(None));
}

#[test]
fn a_server_that_ssh_would_read_as_an_option_is_refused() {
    for text in [
        "on",
        "on -oProxyCommand=x",
        "on a b c",
        "on a -i",
        "on --resume",
    ] {
        assert!(asked(&words(text)).unwrap_err().contains("SSH"), "{text}");
    }
    assert!(asked(&["on".into(), "a b".into()]).is_err());
}
