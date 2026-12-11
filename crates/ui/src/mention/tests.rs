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
        agents: vec![entry("explore")],
        ..Known::default()
    };
    known.set_files(vec!["crates/cli/src/fleet/rows.rs".to_string()]);
    known
}

fn dark() -> Theme {
    Theme::new(Level::TrueColor).with_shade(Shade::Dark)
}

fn chip(label: &str, name: &str) -> String {
    format!(" {label}  {name} ")
}

fn plain(text: &str) -> String {
    paint(&Theme::new(Level::Plain), &known().shown(text))
}

#[test]
fn a_known_mention_becomes_a_chip_with_its_kind_and_name() {
    assert_eq!(
        plain("@explore olá"),
        format!("{} olá", chip("agent", "explore"))
    );
    assert_eq!(
        plain("#crates/cli/src/fleet/rows.rs e #explore"),
        format!(
            "{} e #explore",
            chip("file", "crates/cli/src/fleet/rows.rs")
        )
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
    assert_eq!(
        plain("ask @explore, then"),
        format!("ask {}, then", chip("agent", "explore"))
    );
}

#[test]
fn a_chip_keeps_together_when_the_text_wraps() {
    let shown = known().shown("look @explore");
    let rows = crate::theme::wrap(&shown, 20);
    assert_eq!(rows[0], "look");
    assert_eq!(strip(&paint(&dark(), &rows[1])), chip("agent", "explore"));
}

#[test]
fn the_label_sits_on_a_slate_block_and_the_name_on_a_darker_one() {
    let chip = paint(&dark(), &known().shown("@explore"));
    assert_eq!(
        chip,
        "\x1b[48;2;154;166;188;30;1m agent \x1b[22;39m\x1b[48;2;40;40;40;38;2;140;140;140m explore \x1b[39m\x1b[49m"
    );
}

#[test]
fn text_that_only_looks_like_a_chip_is_left_alone() {
    let gap = '\u{a0}';
    let text = format!("a{gap}b{gap}{gap}c");
    assert_eq!(paint(&dark(), &text), text);
}

#[test]
fn each_label_is_as_wide_as_its_own_word() {
    let theme = Theme::new(Level::Plain);
    let widths: Vec<usize> = KINDS
        .into_iter()
        .map(|kind| crate::theme::width(&theme.chip(kind, "x")))
        .collect();
    let words: Vec<usize> = KINDS
        .into_iter()
        .map(|kind| kind.label().chars().count() + 5)
        .collect();
    assert_eq!(widths, words);
    assert_eq!(theme.chip(Mention::Dir, "src/"), " dir  src/ ");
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
        plain("look in #crates/cli/"),
        format!("look in {}", chip("dir", "crates/cli/"))
    );
}

#[test]
fn a_function_of_a_known_file_becomes_a_function_chip() {
    assert_eq!(
        plain("fix #crates/cli/src/fleet/rows.rs:draw_row now"),
        format!(
            "fix {} now",
            chip("function", "crates/cli/src/fleet/rows.rs:draw_row")
        )
    );
    assert_eq!(plain("#nowhere.rs:main"), "#nowhere.rs:main");
    assert_eq!(
        plain("#crates/cli/src/fleet/rows.rs:"),
        format!("{}:", chip("file", "crates/cli/src/fleet/rows.rs"))
    );
}
