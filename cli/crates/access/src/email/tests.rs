use super::email;

#[test]
fn an_email_is_kept_trimmed_and_an_empty_one_clears_it() {
    assert_eq!(email("  ana@example.com ").unwrap(), "ana@example.com");
    assert_eq!(
        email("ana.lima+board@mail.example.co.uk").unwrap(),
        "ana.lima+board@mail.example.co.uk"
    );
    assert_eq!(email("joão@exemplo.com.br").unwrap(), "joão@exemplo.com.br");
    assert_eq!(email("   ").unwrap(), "");
}

#[test]
fn what_is_not_an_email_is_refused_with_what_to_write() {
    let refused = [
        "ana",
        "ana@",
        "@example.com",
        "ana@example",
        "ana@@example.com",
        "ana lima@example.com",
        "ana@exa mple.com",
        "ana@-example.com",
        "ana@example..com",
        ".ana@example.com",
        "ana\n@example.com",
        "<ana>@example.com",
    ];
    for given in refused {
        let why = email(given).unwrap_err();
        assert!(why.contains("ana@example.com"), "{given}");
    }
    assert!(email(&format!("{}@example.com", "a".repeat(65))).is_err());
    assert!(email(&format!("ana@{}.com", "a".repeat(250))).is_err());
}
