use super::*;

#[test]
fn streamed_pieces_of_one_kind_join_and_a_new_kind_starts_its_own() {
    let mut op = Op::Stream("Hel".to_string(), false);
    assert!(op.absorb(&Op::Stream("lo".to_string(), false)));
    assert!(!op.absorb(&Op::Stream("hmm".to_string(), true)));
    assert_eq!(op, Op::Stream("Hello".to_string(), false));
    let mut tokens = Op::Tokens(3);
    assert!(tokens.absorb(&Op::Tokens(4)));
    assert_eq!(tokens, Op::Tokens(7));
    assert!(!Op::BeginTurn.absorb(&Op::BeginTurn));
}

#[test]
fn the_welcome_title_names_the_program_and_its_version() {
    let shown = title(&theme::Theme::new(theme::Level::Plain));
    let expected = format!(
        "{} {} v{}",
        theme::STAR,
        sys::brand::name(),
        env!("CARGO_PKG_VERSION")
    );
    assert_eq!(shown, expected);
}

#[test]
fn blank_lines_part_the_folder_from_the_title_and_close_the_welcome() {
    let plain = theme::Theme::new(theme::Level::Plain);
    let shown = header(&plain, &["  /work".to_string()]);
    let rows: Vec<&str> = shown.split('\n').collect();
    assert_eq!(rows[1..], ["", "  /work", ""]);
}
