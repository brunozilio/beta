use super::{Asked, Wanted, asked, run};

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
fn a_server_is_named_by_its_address_with_its_folder_and_session() {
    let expected = Wanted {
        destination: "beta.acme.com".into(),
        folder: "work".into(),
        resume: "s1".into(),
    };
    assert_eq!(wanted("connect beta.acme.com work --resume s1"), expected);
    assert_eq!(wanted("connect"), Wanted::default());
    assert_eq!(asked(&words("connected")), Ok(None));
    assert_eq!(asked(&words("disconnect")), Ok(Some(Asked::Disconnect)));
}

#[test]
fn anything_else_is_answered_with_what_the_command_takes() {
    for text in [
        "connect -i key a",
        "connect a b c",
        "connect --resume",
        "disconnect now",
    ] {
        assert!(
            asked(&words(text)).unwrap_err().contains("--resume"),
            "{text}"
        );
    }
    assert!(run("/h", Asked::Connect(wanted("connect me@beta.acme.com"))).is_err());
}
