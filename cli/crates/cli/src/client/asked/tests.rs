use super::{Asked, Wanted, asked};

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

fn wanted(text: &str) -> Wanted {
    match asked(&words(text)) {
        Ok(Some(Asked::Connect(wanted))) => wanted,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_server_is_named_with_its_folder_key_and_session() {
    let full = wanted("connect -i /k me@there work --resume s1");
    let expected = Wanted {
        destination: "me@there".into(),
        identity: Some("/k".into()),
        folder: "work".into(),
        resume: "s1".into(),
    };
    assert_eq!(full, expected);
    assert_eq!(asked(&words("connected")), Ok(None));
    assert_eq!(asked(&words("disconnect")), Ok(Some(Asked::Disconnect)));
    assert!(asked(&words("disconnect now")).is_err());
}

#[test]
fn an_address_goes_through_the_web_and_a_user_or_an_alias_through_ssh() {
    for web in [
        "connect",
        "connect beta.acme.com",
        "connect http://localhost:1",
    ] {
        assert!(!wanted(web).over_ssh(), "{web}");
    }
    for ssh in [
        "connect me@beta.acme.com",
        "connect vps",
        "connect -i k 1.2.3.4",
    ] {
        assert!(wanted(ssh).over_ssh(), "{ssh}");
    }
}

#[test]
fn a_server_that_ssh_would_read_as_an_option_is_refused() {
    for text in [
        "connect -oProxyCommand=x",
        "connect a b c",
        "connect a -i",
        "connect --resume",
    ] {
        assert!(asked(&words(text)).unwrap_err().contains("SSH"), "{text}");
    }
    assert!(asked(&["connect".into(), "a b".into()]).is_err());
}
