use super::*;

fn draft(text: &str, cursor: usize) -> Draft {
    Draft {
        text: text.to_string(),
        cursor,
        anchor: None,
    }
}

#[test]
fn typing_in_the_middle_keeps_what_follows() {
    let mut typed = draft("olá mundo", "olá ".len());
    typed.insert("grande ");
    assert_eq!(typed.text, "olá grande mundo");
    assert_eq!(typed.after(), "mundo");
}

#[test]
fn moving_and_erasing_respects_accents() {
    let mut typed = draft("ação", 0);
    typed.end();
    typed.left();
    typed.backspace();
    assert_eq!(typed.text, "aço");
}

#[test]
fn words_are_jumped_and_erased_whole() {
    let mut typed = draft("cargo test --all", 16);
    typed.word_left();
    assert_eq!(typed.after(), "--all");
    typed.word_right();
    assert_eq!(typed.cursor, 16);
    typed.delete_word();
    assert_eq!(typed.text, "cargo test ");
}

#[test]
fn a_slash_at_the_start_completes_a_command_and_an_at_a_path() {
    assert_eq!(
        draft("/com", 4).completing(),
        Some((Completing::Command, "com"))
    );
    assert_eq!(draft("veja /com", 9).completing(), None);
    assert_eq!(
        draft("veja @src/ma", 12).completing(),
        Some((Completing::Mention, "src/ma"))
    );
    let mut typed = draft("veja @src/ma", 12);
    typed.complete("src/main.rs");
    assert_eq!(typed.text, "veja @src/main.rs ");
    assert_eq!(typed.cursor, typed.text.len());
}

#[test]
fn home_and_end_stay_on_the_line() {
    let mut typed = draft("um\ndois", 5);
    typed.home();
    assert_eq!(typed.cursor, 3);
    typed.end();
    assert_eq!(typed.cursor, 7);
}
