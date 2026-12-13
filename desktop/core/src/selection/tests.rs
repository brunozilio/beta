use crate::draft::Draft;

fn draft(text: &str) -> Draft {
    let mut draft = Draft::default();
    draft.set(text);
    draft
}

#[test]
fn shift_with_a_move_selects_and_typing_replaces_it() {
    let mut typed = draft("cargo test");
    typed.moving(true, Draft::word_left);
    assert_eq!(typed.selected(), Some("test"));
    typed.insert("build");
    assert_eq!(typed.text, "cargo build");
    assert_eq!(typed.selection(), None);
}

#[test]
fn a_plain_move_drops_the_selection() {
    let mut typed = draft("abc");
    typed.select_all();
    typed.moving(false, Draft::left);
    assert_eq!(typed.selection(), None);
}

#[test]
fn erasing_a_selection_erases_only_it() {
    let mut typed = draft("um dois três");
    typed.place(0, 3, false);
    typed.place(0, 8, true);
    assert_eq!(typed.selected(), Some("dois "));
    typed.backspace();
    assert_eq!(typed.text, "um três");
}

#[test]
fn a_click_lands_on_its_line_and_column_inside_the_text() {
    let typed = draft("ação\nb");
    assert_eq!(typed.offset(0, 2), "aç".len());
    assert_eq!(typed.offset(0, 99), "ação".len());
    assert_eq!(typed.offset(1, 1), typed.text.len());
    assert_eq!(typed.offset(7, 0), typed.text.len());
}
