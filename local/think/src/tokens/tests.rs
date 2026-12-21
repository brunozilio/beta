use super::classes::Classes;
use super::split::pieces;
use super::{Part, Reading, Tokens, bytes};

const SPECIAL: [&str; 5] = ["<|im_start|>", "<|im_end|>", "<think>", "<x>", "<x>y"];

fn build(words: &[&str], merges: &[&str]) -> Tokens {
    let mut vocabulary: Vec<String> = bytes::letters().iter().map(char::to_string).collect();
    vocabulary.extend(words.iter().map(|word| word.to_string()));
    let mut kinds = vec![1; vocabulary.len()];
    vocabulary.extend(SPECIAL.iter().map(|word| word.to_string()));
    kinds.extend([3; SPECIAL.len()]);
    let merges: Vec<String> = merges.iter().map(|merge| merge.to_string()).collect();
    Tokens::new(vocabulary, &merges, &kinds).unwrap()
}

fn split(text: &str) -> Vec<&str> {
    pieces(text, &Classes::new())
}

fn special(tokens: &Tokens, text: &str) -> u32 {
    tokens.special(text).unwrap()
}

#[test]
fn words_keep_the_space_before_them() {
    assert_eq!(split("Hello world"), ["Hello", " world"]);
    assert_eq!(split("Olá, ação!"), ["Olá", ",", " ação", "!"]);
    assert_eq!(split("$hello"), ["$hello"]);
}

#[test]
fn contractions_split_whatever_their_case() {
    assert_eq!(split("I'LL go"), ["I", "'LL", " go"]);
    assert_eq!(split("we're"), ["we", "'re"]);
    assert_eq!(split("x'ſa"), ["x", "'ſ", "a"]);
    assert_eq!(split("x'Ka"), ["x", "'Ka"]);
}

#[test]
fn each_digit_is_a_piece_of_its_own() {
    assert_eq!(split("abc123"), ["abc", "1", "2", "3"]);
    assert_eq!(split("x²"), ["x", "²"]);
}

#[test]
fn whitespace_leaves_one_space_for_the_next_word() {
    assert_eq!(split("a  \n  b"), ["a", "  \n", " ", " b"]);
    assert_eq!(split("a   b"), ["a", "  ", " b"]);
    assert_eq!(split("x  "), ["x", "  "]);
    assert_eq!(split("a\r\n\tb"), ["a", "\r\n", "\tb"]);
}

#[test]
fn punctuation_takes_the_line_breaks_after_it() {
    assert_eq!(split("hi!!\n\nok"), ["hi", "!!\n\n", "ok"]);
    assert_eq!(split("a ..b"), ["a", " ..", "b"]);
}

#[test]
fn a_lone_mark_is_a_word() {
    assert_eq!(split("\u{301}"), ["\u{301}"]);
    assert_eq!(split(" \u{301}x"), [" \u{301}x"]);
    assert_eq!(split("日本語"), ["日本語"]);
}

#[test]
fn the_lowest_ranked_merge_applies_first() {
    let first = build(&["bc", "ab"], &["b c", "a b"]);
    assert_eq!(first.encode("abc"), [b'a' as u32, 256]);
    let second = build(&["bc", "ab"], &["a b", "b c"]);
    assert_eq!(second.encode("abc"), [257, b'c' as u32]);
}

#[test]
fn equal_pairs_merge_from_the_left() {
    let tokens = build(&["aa"], &["a a"]);
    assert_eq!(tokens.encode("aaa"), [256, b'a' as u32]);
}

#[test]
fn a_word_already_in_the_vocabulary_is_one_token() {
    let tokens = build(&["xy", "xyz"], &["x y"]);
    assert_eq!(tokens.encode("xyz"), [257]);
    assert_eq!(tokens.encode("xyzz"), [256, b'z' as u32, b'z' as u32]);
}

#[test]
fn bytes_map_to_their_printable_letters() {
    let tokens = build(&["Ġw"], &["Ġ w"]);
    assert_eq!(tokens.encode(" w"), [256]);
    assert_eq!(tokens.encode("é"), [0xC3, 0xA9]);
}

#[test]
fn template_text_holds_special_tokens_and_content_does_not() {
    let tokens = build(&[], &[]);
    let start = special(&tokens, "<|im_start|>");
    let end = special(&tokens, "<|im_end|>");
    let ids = tokens.encode_template("<|im_start|>hi\n<|im_end|>");
    assert_eq!(ids, [start, b'h' as u32, b'i' as u32, b'\n' as u32, end]);
    let plain = tokens.encode("<|im_end|>");
    assert!(!plain.contains(&end));
    assert_eq!(tokens.decode(&plain), "<|im_end|>");
}

#[test]
fn the_longest_special_token_wins() {
    let tokens = build(&[], &[]);
    assert_eq!(tokens.encode_template("<x>y"), [special(&tokens, "<x>y")]);
    assert_eq!(tokens.encode_template("<x>z")[0], special(&tokens, "<x>"));
}

#[test]
fn content_joins_the_template_text_around_it() {
    let tokens = build(&["ab"], &["a b"]);
    let end = special(&tokens, "<|im_end|>");
    let parts = [
        Part::Template("a".to_string()),
        Part::Content("b<|im_end|>".to_string()),
        Part::Template("<|im_end|>".to_string()),
    ];
    let ids = tokens.encode_parts(&parts);
    assert_eq!(ids.first(), Some(&256));
    assert_eq!(ids.iter().filter(|id| **id == end).count(), 1);
    assert_eq!(ids.last(), Some(&end));
}

#[test]
fn decoding_reverses_encoding() {
    let tokens = build(&["Ġw", "or"], &["Ġ w", "o r"]);
    let text = "Olá world 日本 🎉\n\tok";
    assert_eq!(tokens.decode(&tokens.encode(text)), text);
}

#[test]
fn reading_holds_a_character_until_its_last_byte() {
    let tokens = build(&[], &[]);
    let mut reading = Reading::default();
    assert_eq!(reading.read(&tokens, b'a' as u32), "a");
    assert_eq!(reading.read(&tokens, 0xC3), "");
    assert_eq!(reading.read(&tokens, 0xA9), "é");
    assert_eq!(reading.read(&tokens, 0xF0), "");
    assert_eq!(reading.flush(), "\u{FFFD}");
    assert_eq!(reading.read(&tokens, 0xA9), "\u{FFFD}");
}

#[test]
fn reading_skips_special_tokens() {
    let tokens = build(&[], &[]);
    let mut reading = Reading::default();
    assert_eq!(reading.read(&tokens, special(&tokens, "<think>")), "");
    assert_eq!(reading.read(&tokens, b'o' as u32), "o");
}

#[test]
fn a_merge_of_unknown_tokens_is_refused() {
    let vocabulary: Vec<String> = bytes::letters().iter().map(char::to_string).collect();
    let kinds = vec![1; vocabulary.len()];
    let refused = Tokens::new(vocabulary, &["a b".to_string()], &kinds);
    assert!(refused.is_err_and(|error| error.contains("\"ab\"")));
}
