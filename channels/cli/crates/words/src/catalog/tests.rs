use super::*;

#[test]
fn each_line_is_an_english_text_and_its_translation() {
    let parsed = parse("Back\tVoltar\n\nCancel\tCancelar\n");
    assert_eq!(
        parsed,
        vec![
            ("Back".to_string(), "Voltar".to_string()),
            ("Cancel".to_string(), "Cancelar".to_string()),
        ]
    );
}

#[test]
fn escapes_carry_line_breaks_tabs_and_backslashes() {
    let parsed = parse("a\\nb\\tc\\\\d\tx\\ny\n");
    assert_eq!(parsed[0].0, "a\nb\tc\\d");
    assert_eq!(parsed[0].1, "x\ny");
}
