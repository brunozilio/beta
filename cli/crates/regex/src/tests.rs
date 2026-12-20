use super::*;
use std::time::{Duration, Instant};

fn hits(pattern: &str, text: &str) -> bool {
    Regex::new(pattern, false).unwrap().is_match(text)
}

#[test]
fn literals_match_anywhere_in_the_text() {
    assert!(hits("main", "fn main() {}"));
    assert!(!hits("main", "fn mian() {}"));
}

#[test]
fn the_dot_matches_any_one_character() {
    assert!(hits("m.in", "domain"));
    assert!(!hits("m.in", "min"));
}

#[test]
fn classes_and_their_negations_match_one_character() {
    assert!(hits("v[0-9]", "v7"));
    assert!(!hits("v[^0-9]", "v7"));
    assert!(hits("v[^0-9]", "vx"));
}

#[test]
fn shorthands_match_digits_words_and_spaces() {
    assert!(hits(r"\d\d", "id 42"));
    assert!(!hits(r"\d\d", "id 4"));
    assert!(hits(r"\w+\s=", "count ="));
    assert!(hits(r"\D", "1a"));
    assert!(!hits(r"^\S+$", "two words"));
}

#[test]
fn escapes_make_special_characters_literal() {
    assert!(hits(r"a\.b", "a.b"));
    assert!(!hits(r"a\.b", "axb"));
    assert!(hits(r"\(\)", "call()"));
    assert!(hits(r"\t", "a\tb"));
}

#[test]
fn anchors_hold_the_match_to_the_ends() {
    assert!(hits("^package", "package com.acme;"));
    assert!(!hits("^package", "  package"));
    assert!(hits(";$", "import a;"));
    assert!(!hits(";$", "a; b"));
    assert!(hits("^$", ""));
}

#[test]
fn word_boundaries_find_whole_words() {
    assert!(hits(r"\bid\b", "the id is"));
    assert!(!hits(r"\bid\b", "the idea"));
    assert!(hits(r"\Bdea", "idea"));
}

#[test]
fn quantifiers_repeat_the_atom_before_them() {
    assert!(hits("^ab*c$", "ac"));
    assert!(hits("^ab+c$", "abbc"));
    assert!(!hits("^ab+c$", "ac"));
    assert!(hits("^colou?r$", "color"));
    assert!(hits("^a{2,3}$", "aaa"));
    assert!(!hits("^a{2,3}$", "aaaa"));
    assert!(hits("^a{2,}$", "aaaaa"));
    assert!(!hits("^a{2}$", "a"));
    assert!(hits("^a+?$", "aa"));
}

#[test]
fn alternation_and_groups_combine() {
    assert!(hits("^(get|set)Name$", "setName"));
    assert!(!hits("^(get|set)Name$", "putName"));
    assert!(hits("^(?:ab)+$", "ababab"));
    assert!(hits("class|interface", "public interface Port"));
}

#[test]
fn ignoring_case_matches_any_casing() {
    let regex = Regex::new("select [a-z]+", true).unwrap();
    assert!(regex.is_match("SELECT Name"));
    assert!(!Regex::new("select", false).unwrap().is_match("SELECT"));
}

#[test]
fn a_plain_pattern_is_answered_without_running_the_machine() {
    let regex = Regex::new("needle", false).unwrap();
    assert!(regex.exact);
    assert!(regex.is_match("a needle here"));
}

#[test]
fn escaping_text_makes_a_pattern_that_matches_only_it() {
    let text = "a.b(c)*[d]{e}|^$\\";
    assert!(hits(&escape(text), text));
    assert!(!hits(&escape("a.b"), "axb"));
}

#[test]
fn pathological_patterns_run_in_linear_time() {
    let text = format!("{}!", "a".repeat(20_000));
    let started = Instant::now();
    for pattern in ["(a+)+$", "^(a|aa)*$", "^(a*)*$", "^(a|a?)+$", "(.*a){20}$"] {
        assert!(!hits(pattern, &text), "{pattern}");
    }
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn empty_loops_end() {
    assert!(hits("^(a*)*$", "aaa"));
    assert!(hits("^()*$", ""));
    assert!(hits("^(^)*x", "x"));
}

#[test]
fn a_class_repeated_past_the_budget_by_its_items_is_refused() {
    let class: String = ('\u{100}'..'\u{2810}').collect();
    let pattern = format!("(?:[{class}]{{1000}}){{19}}");
    assert!(Regex::new(&pattern, false).is_err());
    assert!(Regex::new(&format!("[{class}]"), false).is_ok());
}

#[test]
fn matching_stops_when_its_fuel_runs_out() {
    let regex = Regex::new("(?:[^z]x){50}q", false).unwrap();
    let text = format!("{}bq", "ax".repeat(500));
    let mut little = 1_000;
    assert!(regex.is_match_within(&text, &mut little).is_err());
    let mut plenty = usize::MAX;
    assert_eq!(regex.is_match_within(&text, &mut plenty), Ok(false));
}
