use super::{clipped, edited, named, provisional};

const ASKED: &str = "Na tela de clientes o filtro perde o que foi digitado quando a pessoa volta da ficha. Quero que ele guarde a busca, a ordem e a página, também no celular, e que o botão de limpar volte tudo ao começo sem recarregar.";

#[test]
fn a_long_paragraph_is_kept_whole_and_named_after_its_first_sentence() {
    let whole = ASKED.repeat(200);
    let made = named(&whole, "");
    assert_eq!(made.description, whole);
    assert_eq!(
        made.title,
        "Na tela de clientes o filtro perde o que foi digitado…"
    );
}

#[test]
fn a_long_first_line_stays_with_the_lines_below_it() {
    let made = named(ASKED, "\n- one\n- two");
    assert_eq!(made.description, format!("{ASKED}\n\n- one\n- two"));
}

#[test]
fn a_short_first_line_is_the_title_as_it_was_written() {
    let made = named("Refund flow.", "\nKeep the receipt");
    assert_eq!(made.title, "Refund flow.");
    assert_eq!(made.description, "Keep the receipt");
    let alone = named("Fix the login button", "");
    assert_eq!(alone.title, "Fix the login button");
    assert_eq!(alone.description, "");
}

#[test]
fn a_title_is_never_cut_inside_a_word() {
    assert_eq!(clipped("one two three", 13), "one two three");
    assert_eq!(clipped("one two three", 12), "one two…");
    assert_eq!(clipped("one two three", 8), "one two…");
    assert_eq!(clipped("one, two", 7), "one…");
    assert_eq!(clipped(&"á".repeat(90), 10), format!("{}…", "á".repeat(9)));
}

#[test]
fn a_provisional_title_is_one_plain_line() {
    assert_eq!(
        provisional("\n## Save the cart. Then ship"),
        "Save the cart"
    );
    assert_eq!(
        provisional("Hi. Save the cart, please."),
        "Hi. Save the cart, please"
    );
    assert_eq!(provisional("Bump to 1.2.3 now? Yes"), "Bump to 1.2.3 now?");
}

#[test]
fn an_edited_title_is_one_line_and_refused_when_too_long_instead_of_cut() {
    assert_eq!(
        edited(" Save\n the\tcart "),
        Ok("Save the cart".to_string())
    );
    assert!(edited(&"a".repeat(200)).is_ok());
    assert!(edited(&"a".repeat(201)).is_err());
}
