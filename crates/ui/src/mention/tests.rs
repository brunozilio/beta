use super::*;
use crate::theme::{Level, Shade, strip};

fn entry(name: &str) -> MenuEntry {
    MenuEntry {
        name: name.to_string(),
        description: String::new(),
    }
}

fn known() -> Known {
    let mut known = Known {
        skills: vec![entry("better-layout")],
        agents: vec![entry("explore")],
        ..Known::default()
    };
    known.set_files(vec!["crates/cli/src/fleet/rows.rs".to_string()]);
    known
}

fn dark() -> Theme {
    Theme::new(Level::TrueColor).with_shade(Shade::Dark)
}

fn plain(text: &str) -> String {
    paint(&Theme::new(Level::Plain), &known().shown(text))
}

#[test]
fn a_known_mention_becomes_a_chip_with_its_kind_and_name() {
    assert_eq!(plain("@explore olá"), " agent  explore  olá");
    assert_eq!(
        plain("@crates/cli/src/fleet/rows.rs e @better-layout"),
        " file   crates/cli/src/fleet/rows.rs  e  skill  better-layout "
    );
}

#[test]
fn unknown_names_addresses_and_half_typed_mentions_stay_as_typed() {
    assert_eq!(
        plain("mail me@explore or @nobody @expl"),
        "mail me@explore or @nobody @expl"
    );
}

#[test]
fn trailing_punctuation_stays_outside_the_chip() {
    assert_eq!(plain("ask @explore, then"), "ask  agent  explore , then");
}

#[test]
fn a_chip_keeps_together_when_the_text_wraps() {
    let shown = known().shown("look @explore");
    let rows = crate::theme::wrap(&shown, 20);
    assert_eq!(rows[0], "look");
    assert_eq!(strip(&paint(&dark(), &rows[1])), " agent  explore ");
}

#[test]
fn the_label_sits_on_a_slate_block_and_the_name_on_a_darker_one() {
    let chip = paint(&dark(), &known().shown("@better-layout"));
    assert_eq!(
        chip,
        "\x1b[48;2;154;166;188;30;1m skill \x1b[22;39m\x1b[48;2;40;40;40;38;2;140;140;140m better-layout \x1b[39m\x1b[49m"
    );
}

#[test]
fn text_that_only_looks_like_a_chip_is_left_alone() {
    let gap = '\u{a0}';
    let text = format!("a{gap}b{gap}{gap}c");
    assert_eq!(paint(&dark(), &text), text);
}

#[test]
fn every_label_takes_the_width_of_the_longest() {
    let theme = Theme::new(Level::Plain);
    let widths: Vec<usize> = KINDS
        .into_iter()
        .map(|kind| crate::theme::width(&theme.chip(kind, "x")))
        .collect();
    assert_eq!(widths, vec![label_width() + 5; KINDS.len()]);
}

#[test]
fn every_folder_above_a_file_can_be_mentioned() {
    assert_eq!(
        known().dirs,
        vec![
            "crates/",
            "crates/cli/",
            "crates/cli/src/",
            "crates/cli/src/fleet/"
        ]
    );
    assert_eq!(
        plain("look in @crates/cli/"),
        "look in  dir    crates/cli/ "
    );
}
