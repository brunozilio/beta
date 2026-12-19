use super::untranslated;

fn words(portuguese: &str, spanish: &str) -> Vec<(String, String)> {
    vec![
        ("portuguese".to_string(), portuguese.to_string()),
        ("spanish".to_string(), spanish.to_string()),
    ]
}

#[test]
fn a_text_the_service_shows_without_a_line_is_named() {
    let service = json::parse(
        r#"{"asks":[{"header":"Token","title":"Your token"}],"token_label":"Use a token"}"#,
    )
    .unwrap();
    let watch = json::parse(r#"{"label":"Watch alerts"}"#).unwrap();
    let given = words(
        "Token\tChave\nYour token\tSua chave\n",
        "Token\tClave\nYour token\tTu clave\n",
    );
    let gaps = untranslated(&[service], &[watch], &given, &["Use a token"]);
    assert_eq!(gaps, ["no translation: Watch alerts"]);
}

#[test]
fn languages_that_differ_or_break_a_line_are_named() {
    let given = words("One\tUm\n", "One\nTwo\tDos\n");
    let gaps = untranslated(&[], &[], &given, &[]);
    assert_eq!(
        gaps,
        [
            "spanish: a line is not english<TAB>translation",
            "spanish: not the lines the others hold"
        ]
    );
}
