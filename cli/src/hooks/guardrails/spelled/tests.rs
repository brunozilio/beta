use super::super::secrets::lexer::{Token, tokens};
use super::{every, plain};

fn back(command: &str, wanted: &str) -> Vec<String> {
    let mut found = tokens(command).into_iter().filter_map(|token| match token {
        Token::Word(word) if word.contains(wanted) => Some(word),
        _ => None,
    });
    let word = found.next_back().unwrap();
    every(command, &word)
}

#[test]
fn a_word_the_shell_would_change_is_shown_as_it_was_written() {
    for (command, wanted, written) in [
        ("ls $d/.git", ".git", "$d/.git"),
        ("ls \"$d/.git\"", ".git", "$d/.git"),
        ("ls ${dir}/.git/config", ".git", "${dir}/.git/config"),
        ("ls a*/.git", ".git", "a*/.git"),
        ("ls [ab]c/.git", ".git", "[ab]c/.git"),
        ("ls {a,b}/.git", ".git", "{a,b}/.git"),
        ("ls $1/.git", ".git", "$1/.git"),
    ] {
        assert_eq!(back(command, wanted), [written], "{command}");
    }
}

#[test]
fn every_way_a_word_is_written_is_found() {
    assert_eq!(
        back("rm $d/.git; rm $other/.git", ".git"),
        ["$d/.git", "$other/.git"]
    );
}

#[test]
fn no_mark_of_the_lexer_is_ever_shown() {
    assert_eq!(plain("a\u{e000}/\u{e001}/\u{e002}/b"), "a*/$…/{…}/b");
    assert_eq!(plain("api/.git"), "api/.git");
}
