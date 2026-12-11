use super::*;
use crate::theme::{Level, Shade, strip};

fn entry(name: &str) -> MenuEntry {
    MenuEntry {
        name: name.to_string(),
        description: String::new(),
    }
}

fn known() -> Known {
    Known {
        files: vec!["crates/cli/src/fleet/rows.rs".to_string()],
        skills: vec![entry("better-layout")],
        agents: vec![entry("general")],
    }
}

fn dark() -> Theme {
    Theme::new(Level::TrueColor).with_shade(Shade::Dark)
}

#[test]
fn each_kind_of_mention_gets_its_own_colour() {
    let text = "@crates/cli/src/fleet/rows.rs palavra @general @better-layout";
    let painted = paint(&dark(), text, &known());
    assert_eq!(strip(&painted), text);
    assert!(painted.contains("\x1b[38;2;229;192;123m@crates/cli/src/fleet/rows.rs\x1b[39m"));
    assert!(painted.contains("\x1b[38;2;97;175;239m@general\x1b[39m"));
    assert!(painted.contains("\x1b[38;2;198;120;221m@better-layout\x1b[39m"));
    assert!(painted.contains(" palavra "));
}

#[test]
fn unknown_names_and_addresses_stay_plain() {
    let text = "mail me@general or @nobody";
    assert_eq!(paint(&dark(), text, &known()), text);
}

#[test]
fn trailing_punctuation_is_left_out_of_the_mention() {
    let painted = paint(&dark(), "ask @general, then", &known());
    assert!(painted.contains("@general\x1b[39m, then"));
}

#[test]
fn found_lists_each_mention_once_in_order() {
    let found = known().found("@better-layout @general @better-layout @x");
    assert_eq!(
        found,
        vec![
            (Mention::Skill, "better-layout".to_string()),
            (Mention::Agent, "general".to_string()),
        ]
    );
}

#[test]
fn chips_name_the_kind_and_wrap_to_the_width() {
    let plain = Theme::new(Level::Plain);
    let found = known().found("@crates/cli/src/fleet/rows.rs @better-layout");
    assert_eq!(
        chips(&plain, &found, 80),
        vec![" file  crates/cli/src/fleet/rows.rs   skill  better-layout"]
    );
    assert_eq!(chips(&plain, &found, 30).len(), 2);
    let coloured = chips(&dark(), &found[1..], 80);
    assert!(coloured[0].starts_with("\x1b[48;2;198;120;221;30;1m skill \x1b[22;39;48;2;55;55;55m"));
}
