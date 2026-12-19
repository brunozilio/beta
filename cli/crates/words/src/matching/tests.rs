use super::*;

fn same(value: &str) -> String {
    value.to_string()
}

#[test]
fn each_value_taken_from_the_text_goes_through_the_inner_translation() {
    let loud = |value: &str| value.to_uppercase();
    let said = refill(
        "cannot save: {}",
        "não salvou: {}",
        "cannot save: disk full",
        &loud,
    );
    assert_eq!(said.as_deref(), Some("não salvou: DISK FULL"));
}

#[test]
fn a_text_built_from_a_template_is_translated_with_its_values() {
    let said = refill(
        "retrying in {}s ({} of {})",
        "tentando de novo em {}s ({} de {})",
        "retrying in 5s (2 of 3)",
        &same,
    );
    assert_eq!(said.as_deref(), Some("tentando de novo em 5s (2 de 3)"));
}

#[test]
fn a_translation_may_put_the_values_in_another_order() {
    let said = refill("{} of {} done", "feito: {1} de {0}", "3 of 7 done", &same);
    assert_eq!(said.as_deref(), Some("feito: 7 de 3"));
}

#[test]
fn a_text_that_does_not_follow_the_template_is_left_alone() {
    assert_eq!(
        refill("retrying in {}s", "x {}", "retrying soon", &same),
        None
    );
    assert_eq!(
        refill("retrying in {}s", "x {}", "retrying in s", &same),
        None
    );
    assert_eq!(refill("in {}s", "x {}", "in 5s and more", &same), None);
}

#[test]
fn only_templates_with_enough_words_and_separated_holes_are_used() {
    assert!(usable("retrying in {}s"));
    assert!(!usable("{}: {}"));
    assert!(!usable("{}{} done"));
    assert!(!usable("plain text"));
}
