use super::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn only_a_bare_init_is_asked() {
    assert_eq!(asked(&words("init")), Ok(true));
    assert_eq!(asked(&words("-p init")), Ok(false));
    assert_eq!(asked(&[]), Ok(false));
    assert!(
        asked(&words("init here"))
            .unwrap_err()
            .contains("no arguments")
    );
}

#[test]
fn it_names_what_it_created_and_what_it_kept() {
    let made = Copied {
        written: vec!["a".into()],
        kept: vec!["b".into()],
        unknown: Vec::new(),
    };
    let mut out = Vec::new();
    told(&made, &mut out);
    let said = String::from_utf8(out).unwrap();
    assert!(said.starts_with("created a\nkept b\ncommit the "));
}
