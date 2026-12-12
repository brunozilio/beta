use super::contact;

fn label(text: &str) -> Option<&'static str> {
    contact(text).map(|found| found.label)
}

#[test]
fn a_real_email_or_phone_is_found_and_shown_in_part() {
    assert_eq!(
        label("contato: maria.silva@acme.com.br"),
        Some("email address")
    );
    assert_eq!(contact("maria@acme.io").unwrap().shown, "…@acme.io");
    for text in [
        "celular (11) 98765-4321",
        "+55 11 98765-4321",
        "phone 415 555 0132 99",
    ] {
        assert_eq!(label(text), Some("phone number"), "{text}");
    }
    assert_eq!(contact("+55 11 98765-4321").unwrap().shown, "…4321");
}

#[test]
fn example_addresses_dates_and_versions_pass() {
    for text in [
        "dev@example.com",
        "someone@app.test",
        "git@github.com:acme/app.git",
        "12345+bot@users.noreply.github.com",
        "deployed 2024-01-15 10:30",
        "version 1.2.3",
        "order 4539148803436467",
        "@types/node",
    ] {
        assert_eq!(label(text), None, "{text}");
    }
}
