use super::{ALONE, REASONS, brief};

const LANGUAGES: [&str; 5] = ["pt", "es", "fr", "de", "it"];
const STORE: &str = "blocked by the store guardrail: ~/.beta/config.json is inside ~/.beta, where the program keeps its own settings, sign-ins, people and records, which nothing a session runs may change; leave it alone, or tell the person what to change there so they do it themselves";
const GIT: &str = "the git guardrail asks: this writes in $d/.git, inside a git folder, where a change can make later git commands run a program. Accept only if you asked for this";

#[test]
fn a_refusal_is_one_short_sentence_with_the_path_once() {
    let said = |language: &str| brief(language, STORE, "Beta").unwrap();
    assert_eq!(
        said("pt"),
        "Bloqueado: ~/.beta guarda logins e configurações do Beta"
    );
    assert_eq!(
        said("en"),
        "Blocked: ~/.beta holds Beta's settings and sign-ins"
    );
}

#[test]
fn a_question_is_the_fact_alone_and_says_what_became_of_it_once_refused() {
    let said = |tail: &str| brief("pt", &format!("{GIT}{tail}"), "Beta").unwrap();
    assert_eq!(said(""), "Escreve em $d/.git, dentro de uma pasta do git");
    assert_eq!(
        said("; the person declined this call; ask what to do instead"),
        "Recusado: escreve em $d/.git, dentro de uma pasta do git"
    );
    assert_eq!(
        said("; only the person can allow this call and no one can in this run; leave it out"),
        "Bloqueado: escreve em $d/.git, dentro de uma pasta do git"
    );
}

#[test]
fn what_a_value_names_is_translated_too() {
    let text = "the git guardrail asks: this sets any git setting, in an editor, which makes later git commands run a program. Accept only if you asked for this";
    let said = brief("pt", text, "Beta").unwrap();
    assert_eq!(
        said,
        "Muda qualquer configuração do git, em um editor, que pode rodar programas"
    );
}

#[test]
fn every_short_form_is_said_in_every_language() {
    for language in LANGUAGES {
        for (_, fact, _) in REASONS.iter().chain(&ALONE) {
            assert_ne!(crate::tr_in(language, fact), *fact, "{language}");
        }
    }
}

#[test]
fn what_no_guardrail_said_has_no_short_form() {
    for text in [
        "blocked by the team guardrail: ask Ana before this",
        "/etc/x is outside the workspace /w; work on files inside it",
        "exit status 1:\nblocked by the git guardrail: no",
    ] {
        assert_eq!(brief("pt", text, "Beta"), None, "{text}");
    }
}
