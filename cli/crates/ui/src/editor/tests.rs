use super::*;

fn at(text: &str, cursor: usize) -> Line {
    Line {
        text: text.to_string(),
        cursor,
    }
}

fn entry(name: &str) -> MenuEntry {
    MenuEntry {
        name: name.to_string(),
        description: String::new(),
    }
}

#[test]
fn word_keys_jump_over_spaces_to_the_word_edges() {
    let mut line = at("one  two three", 9);
    edit(&mut line, &Key::WordLeft);
    assert_eq!(line.cursor, 5);
    edit(&mut line, &Key::WordLeft);
    assert_eq!(line.cursor, 0);
    edit(&mut line, &Key::WordRight);
    assert_eq!(line.cursor, 3);
    edit(&mut line, &Key::WordRight);
    assert_eq!(line.cursor, 8);
    edit(&mut line, &Key::WordRight);
    edit(&mut line, &Key::WordRight);
    assert_eq!(line.cursor, 14);
}

#[test]
fn up_and_down_move_between_rows_keeping_the_column() {
    let mut line = at("first\nab\nthird", 14);
    assert!(vertical(&mut line, true));
    assert_eq!(line.cursor, 8);
    assert!(vertical(&mut line, true));
    assert_eq!(line.cursor, 2);
    assert!(vertical(&mut line, false));
    assert_eq!(line.cursor, 8);
    assert!(vertical(&mut line, false));
    assert_eq!(line.cursor, 11);
}

#[test]
fn up_on_the_first_row_and_down_on_the_last_leave_the_cursor() {
    let mut line = at("one\ntwo", 2);
    assert!(!vertical(&mut line, true));
    assert_eq!(line.cursor, 2);
    line.cursor = 6;
    assert!(!vertical(&mut line, false));
    assert_eq!(line.cursor, 6);
}

#[test]
fn text_is_inserted_at_the_cursor() {
    let mut line = at("ac", 1);
    assert!(edit(&mut line, &Key::Text("b".to_string())));
    assert_eq!(line, at("abc", 2));
}

#[test]
fn newline_key_inserts_a_line_break() {
    let mut line = Line::of("a");
    edit(&mut line, &Key::Newline);
    assert_eq!(line, at("a\n", 2));
}

#[test]
fn backspace_and_delete_respect_the_edges() {
    let mut line = at("ab", 0);
    edit(&mut line, &Key::Backspace);
    edit(&mut line, &Key::Delete);
    assert_eq!(line, at("b", 0));
    edit(&mut line, &Key::Delete);
    assert_eq!(line, at("", 0));
}

#[test]
fn cursor_moves_by_whole_characters() {
    let mut line = Line::of("aé");
    edit(&mut line, &Key::Left);
    assert_eq!(line.cursor, 1);
    edit(&mut line, &Key::Left);
    assert_eq!(line.cursor, 0);
    edit(&mut line, &Key::Left);
    assert_eq!(line.cursor, 0);
    edit(&mut line, &Key::Right);
    assert_eq!(line.cursor, 1);
    edit(&mut line, &Key::End);
    assert_eq!(line.cursor, 3);
    edit(&mut line, &Key::Home);
    assert_eq!(line.cursor, 0);
}

#[test]
fn backspace_removes_a_whole_multibyte_character() {
    let mut line = Line::of("aé");
    edit(&mut line, &Key::Backspace);
    assert_eq!(line, at("a", 1));
}

#[test]
fn kill_keys_cut_before_after_and_by_word() {
    let mut line = at("one two", 4);
    edit(&mut line, &Key::KillBefore);
    assert_eq!(line, at("two", 0));

    let mut line = at("one two", 3);
    edit(&mut line, &Key::KillAfter);
    assert_eq!(line, at("one", 3));

    let mut line = Line::of("one two  ");
    edit(&mut line, &Key::KillWord);
    assert_eq!(line, at("one ", 4));
}

#[test]
fn unknown_keys_are_not_handled() {
    let mut line = Line::of("a");
    assert!(!edit(&mut line, &Key::Unknown));
    assert!(!edit(&mut line, &Key::Up));
    assert_eq!(line, Line::of("a"));
}

#[test]
fn history_walks_back_and_forth_and_restores_the_draft() {
    let mut history = History::default();
    history.add("a").unwrap();
    history.add("b").unwrap();
    assert_eq!(history.older(""), Some("b".to_string()));
    assert_eq!(history.older("x"), Some("a".to_string()));
    assert_eq!(history.older("x"), None);
    assert_eq!(history.newer(), Some("b".to_string()));
    assert_eq!(history.newer(), Some(String::new()));
    assert_eq!(history.newer(), None);
}

#[test]
fn history_skips_empty_and_repeated_entries() {
    let mut history = History::default();
    history.add("").unwrap();
    history.add("a").unwrap();
    history.add("a").unwrap();
    assert_eq!(history.older(""), Some("a".to_string()));
    assert_eq!(history.older(""), None);
}

#[test]
fn history_completes_with_the_newest_longer_entry_that_starts_alike() {
    let mut history = History::default();
    for entry in ["!git status", "!git stash", "!ls", "!git st"] {
        history.add(entry).unwrap();
    }
    assert_eq!(history.completing("!git st"), Some("!git stash"));
    assert_eq!(history.completing("!l"), Some("!ls"));
    assert_eq!(history.completing("!ls"), None);
    assert_eq!(history.completing("!cargo"), None);
}

#[test]
fn history_survives_a_restart_and_keeps_multiline_entries() {
    let dir = std::env::temp_dir().join(format!(
        "{}-history-{}",
        sys::brand::name(),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("history.jsonl");
    let mut first = History::open(file.clone());
    first.add("one").unwrap();
    first.add("two\nlines").unwrap();
    first.add("two\nlines").unwrap();
    let mut second = History::open(file);
    assert_eq!(second.older(""), Some("two\nlines".to_string()));
    assert_eq!(second.older(""), Some("one".to_string()));
    assert_eq!(second.older(""), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn menu_lists_prefix_matches_then_substring_matches() {
    let entries = [entry("help"), entry("hello"), entry("exit")];
    assert_eq!(menu_matches("/he", &entries), vec![0, 1]);
    assert_eq!(menu_matches("/xit", &entries), vec![2]);
    assert_eq!(menu_matches("/", &entries), vec![0, 1, 2]);
}

#[test]
fn menu_is_closed_for_text_that_is_not_a_command_name() {
    let entries = [entry("help")];
    assert!(menu_matches("hi", &entries).is_empty());
    assert!(menu_matches("/x y", &entries).is_empty());
    assert!(menu_matches("/He", &entries).is_empty());
    assert!(menu_matches("/help\n", &entries).is_empty());
}

#[test]
fn a_connect_line_that_carries_a_key_is_kept_out_of_history() {
    let dir = std::env::temp_dir().join(format!(
        "{}-history-key-{}",
        sys::brand::name(),
        std::process::id()
    ));
    let file = dir.join("history.jsonl");
    let mut history = History::open(file.clone());
    history.add("/provider").expect("add");
    history.add("/provider acme").expect("add");
    history.add("/provider acme sk-secret-123").expect("add");
    history.add("  /provider acme sk-secret-123").expect("add");
    assert_eq!(history.older(""), Some("/provider acme".to_string()));
    let saved = std::fs::read_to_string(&file).expect("saved");
    assert!(!saved.contains("sk-secret-123"));
    assert!(saved.contains("/provider acme"));
    let _ = std::fs::remove_dir_all(dir);
}
