use super::{
    BY, HAND, REQUEST, agreed, clipped, edited, made, named, planned, provisional, renamed,
    settled, shortened, subject, told, understood,
};
use crate::card::Card;
use crate::outline;
use crate::value::string;

const STEPS: &str = "# Client list filter\n\n1. One\n2. Two";

const LONG: &str = "Remover a busca de tarefas do sidebar e o texto da lista vazia";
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
    assert_eq!((made.by, alone.by), (HAND, HAND));
    assert_eq!(named(ASKED, "").by, REQUEST);
}

#[test]
fn a_request_with_no_title_waits_for_one_however_short_it_is() {
    let made = named("", "RETIRE ESSA PALAVRA NORMAL: X MIN..\n");
    assert_eq!(made.title, "RETIRE ESSA PALAVRA NORMAL: X MIN.");
    assert_eq!(made.description, "RETIRE ESSA PALAVRA NORMAL: X MIN..");
    assert_eq!(made.by, REQUEST);
    assert_eq!(named(" ", "\n").title, "");
}

#[test]
fn a_title_is_never_cut_inside_a_word() {
    assert_eq!(shortened("one two three", 13), "one two three");
    assert_eq!(shortened("one two three", 12), "one two");
    assert_eq!(shortened("one two three", 7), "one two");
    assert_eq!(shortened("one, two", 6), "one");
    assert_eq!(
        shortened("Save the cart and the total", 24),
        "Save the cart"
    );
    assert_eq!(
        shortened("Remover a busca (do sidebar)", 19),
        "Remover a busca"
    );
    assert_eq!(shortened(&"á".repeat(90), 10), "á".repeat(10));
    assert_eq!(clipped(&"á".repeat(90)), format!("{}…", "á".repeat(59)));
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

fn card(title: &str, description: &str, by: &str) -> Card {
    let fields = vec![
        ("title", string(title)),
        ("description", string(description)),
        (BY, string(by)),
    ];
    Card::blank("a", fields)
}

#[test]
fn a_model_s_answer_becomes_one_short_plain_line() {
    let is = |answer: &str| made(answer).unwrap_or_default();
    assert_eq!(
        is("\n \u{201c}Filtro de clientes.\u{201d} \nmore"),
        "Filtro de clientes"
    );
    assert_eq!(is("**Cart\u{7}\u{202e} total**"), "Cart total");
    assert_eq!(is("Bump to v1.2"), "Bump to v1.2");
    assert_eq!(is(LONG), LONG);
    assert_eq!(is(&format!("{LONG}…")), LONG);
    let longest = is(&"many words ".repeat(20));
    assert!(longest.chars().count() <= 120 && longest.ends_with("words"));
    assert_eq!(made(" \n\"\" "), None);
}

#[test]
fn a_late_title_never_replaces_the_one_a_person_wrote() {
    let mut waiting = card("Na tela…", ASKED, REQUEST);
    assert!(renamed(&mut waiting, "Client list filter"));
    assert_eq!(waiting.text("title"), "Client list filter");
    assert!(!renamed(&mut waiting, "Again"));
    let mut edited = card("Mine", ASKED, HAND);
    assert!(!renamed(&mut edited, "Client list filter"));
    assert_eq!(edited.text("title"), "Mine");
}

#[test]
fn a_plan_names_only_a_task_still_waiting_for_its_title() {
    let mut waiting = card("Na tela…", ASKED, REQUEST);
    planned(&mut waiting, outline::planned("No steps yet"));
    assert_eq!(waiting.text("title"), "Na tela…");
    planned(&mut waiting, outline::planned(STEPS));
    assert_eq!(waiting.text("title"), "Client list filter");
    let mut typed = card("Mine", ASKED, HAND);
    planned(&mut typed, outline::planned(STEPS));
    assert_eq!(typed.text("title"), "Mine");
}

#[test]
fn a_task_from_before_keeps_its_words_and_takes_its_plan_s_title() {
    let long: String = ASKED.chars().take(200).collect();
    let mut old = card(&long, "", "");
    old.push(outline::planned(STEPS));
    assert!(settled(&mut old));
    assert_eq!(old.text("title"), "Client list filter");
    assert_eq!(old.text("description"), long.trim());
    assert!(!settled(&mut old));
    let mut unplanned = card(&long, "- rest", "");
    assert!(settled(&mut unplanned));
    assert_eq!(unplanned.text("description"), format!("{long}\n- rest"));
    let mut issue = card(&long, "", "");
    issue.say("source", "jira");
    assert!(!settled(&mut issue));
    assert!(!settled(&mut card("Fix the login button", "", "")));
    assert!(!settled(&mut card(&long[..90], "typed on purpose", "")));
}

fn planned_as(title: &str, by: &str) -> Card {
    let mut card = card(title, ASKED, by);
    card.push(outline::planned(&format!("# {LONG}\n\n1. One\n2. Two")));
    card
}

#[test]
fn a_plan_s_title_is_kept_whole() {
    let mut waiting = card("Na tela…", ASKED, REQUEST);
    planned(
        &mut waiting,
        outline::planned(&format!("# {LONG}\n\n1. One\n2. Two")),
    );
    assert_eq!(waiting.text("title"), LONG);
}

#[test]
fn a_title_stored_cut_is_repaired_from_its_plan() {
    let cut = "Remover a busca de tarefas do sidebar e o texto da lista…";
    for by in ["plan", "model"] {
        let mut old = planned_as(cut, by);
        assert!(settled(&mut old));
        assert_eq!(old.text("title"), LONG);
        assert!(!settled(&mut old));
    }
    let mut alone = card(cut, ASKED, "model");
    assert!(settled(&mut alone));
    assert_eq!(alone.text("title"), cut.trim_end_matches('…'));
    let mut mine = planned_as("Wait…", HAND);
    assert!(!settled(&mut mine));
}

#[test]
fn a_pull_request_is_never_named_with_a_provisional_title() {
    assert_eq!(told(&planned_as("Na tela…", REQUEST)), LONG);
    let sentence =
        "Na tela de clientes o filtro perde o que foi digitado quando a pessoa volta da ficha";
    assert_eq!(told(&card("Na tela…", ASKED, REQUEST)), sentence);
    let endless = "palavra ".repeat(100);
    let long = told(&card("palavra…", &endless, REQUEST));
    assert!(long.chars().count() <= 240 && long.ends_with("palavra"));
    assert_eq!(told(&card("Mine", ASKED, HAND)), "Mine");
}

#[test]
fn a_commit_s_subject_is_conventional_and_leaves_nothing_dangling() {
    assert_eq!(subject(LONG), format!("feat: {}", LONG.to_lowercase()));
    assert_eq!(
        subject("fix(cart): Keep the total"),
        "fix(cart): Keep the total"
    );
    assert_eq!(subject("Note: Keep it"), "feat: note: keep it");
    let long = subject("Remover a busca de tarefas do sidebar e tirar todo o texto da lista");
    assert_eq!(
        long,
        "feat: remover a busca de tarefas do sidebar e tirar todo o texto"
    );
}

#[test]
fn a_task_is_understood_once_and_only_after_the_agent_said_something() {
    let said = |words: &str| crate::card::item("result", vec![("text", string(words))]);
    let mut waiting = card("Na tela…", ASKED, REQUEST);
    waiting.push(said(" "));
    assert!(!understood(&mut waiting));
    waiting.push(said("Kept it"));
    assert!(understood(&mut waiting) && !understood(&mut waiting));
    for by in [HAND, ""] {
        let mut theirs = card("Mine", ASKED, by);
        theirs.push(said("Kept it"));
        assert!(!understood(&mut theirs));
        assert!(!agreed(&mut theirs, "Client list filter"));
        assert_eq!(theirs.text("title"), "Mine");
    }
    for by in [REQUEST, "model", "plan"] {
        let mut ours = card("Na tela…", ASKED, by);
        assert!(agreed(&mut ours, "Client list filter"));
        assert_eq!(
            (ours.text("title"), ours.text(BY)),
            ("Client list filter", "model")
        );
    }
}
