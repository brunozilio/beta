use super::*;

fn plain() -> Theme {
    Theme::new(Level::Plain)
}

#[test]
fn drawable_text_keeps_glyphs_only_where_the_fonts_have_them() {
    let drawn = drawable("⏵⏵ accept edits on · ⏸ plan");
    if cfg!(target_os = "macos") {
        assert_eq!(drawn, "⏵⏵ accept edits on · ⏸ plan");
    } else {
        assert_eq!(drawn, "▸▸ accept edits on · ▌▌ plan");
    }
}

#[test]
fn a_link_names_its_address_once_with_an_id_and_closes_itself() {
    let link = Theme::new(Level::TrueColor).link("https://a.test/x");
    assert!(link.starts_with("\x1b]8;id="));
    assert!(link.ends_with(&format!("https://a.test/x{LINK_OFF}")));
    assert_eq!(strip(&link), "https://a.test/x");
    assert_eq!(link, Theme::new(Level::Ansi16).link("https://a.test/x"));
}

#[test]
fn a_link_stays_plain_text_without_colours_or_with_control_characters() {
    let theme = Theme::new(Level::TrueColor);
    assert_eq!(
        Theme::new(Level::Plain).link("https://a.test"),
        "https://a.test"
    );
    assert_eq!(theme.link("https://a.test\x07x"), "https://a.test\x07x");
}

#[test]
fn level_is_plain_without_a_terminal_or_with_no_color() {
    assert_eq!(
        level(false, false, "xterm-256color", "truecolor"),
        Level::Plain
    );
    assert_eq!(
        level(true, true, "xterm-256color", "truecolor"),
        Level::Plain
    );
    assert_eq!(level(true, false, "dumb", ""), Level::Plain);
}

#[test]
fn level_follows_the_terminal_capabilities() {
    assert_eq!(level(true, false, "xterm", "truecolor"), Level::TrueColor);
    assert_eq!(level(true, false, "xterm-256color", ""), Level::Ansi256);
    assert_eq!(level(true, false, "xterm", ""), Level::Ansi16);
}

#[test]
fn plain_theme_adds_no_escape_codes() {
    assert_eq!(plain().accent("x"), "x");
    assert_eq!(plain().thought("x"), "x");
    assert_eq!(plain().red("x"), "x");
}

#[test]
fn each_mode_has_its_own_colour_and_others_take_the_accent() {
    let theme = Theme::new(Level::TrueColor);
    assert_eq!(
        theme.mode("accept_edits", "x"),
        "\x1b[38;2;175;135;255mx\x1b[39m"
    );
    assert_eq!(theme.mode("plan", "x"), "\x1b[38;2;72;150;140mx\x1b[39m");
    assert_eq!(theme.mode("bypass", "x"), "\x1b[38;2;255;107;128mx\x1b[39m");
    assert_eq!(theme.mode("custom", "x"), theme.accent("x"));
    let light = theme.with_shade(Shade::Light);
    assert_eq!(light.mode("plan", "x"), "\x1b[38;2;0;102;102mx\x1b[39m");
    assert_eq!(Theme::new(Level::Plain).mode("bypass", "x"), "x");
}

#[test]
fn true_colour_accent_uses_the_brand_rgb() {
    let theme = Theme::new(Level::TrueColor);
    assert_eq!(theme.accent("x"), "\x1b[38;2;215;119;87mx\x1b[39m");
    assert_eq!(theme.dim("x"), "\x1b[38;2;140;140;140mx\x1b[39m");
    assert_eq!(Theme::new(Level::Ansi16).dim("x"), "\x1b[2mx\x1b[22m");
}

#[test]
fn band_fills_the_row_only_when_the_background_is_known() {
    let theme = Theme::new(Level::Ansi256);
    assert_eq!(theme.band("ab", 4), "ab");
    let light = theme.with_shade(Shade::Light);
    assert_eq!(light.band("ab", 4), "\x1b[48;5;255mab  \x1b[49m");
    let dark = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
    assert!(dark.band("ab", 4).starts_with("\x1b[48;2;55;55;55m"));
    assert_eq!(plain().with_shade(Shade::Dark).band("ab", 4), "ab");
}

#[test]
fn colorfgbg_names_the_background() {
    assert_eq!(shade_from_colorfgbg("0;15"), Shade::Light);
    assert_eq!(shade_from_colorfgbg("15;default;0"), Shade::Dark);
    assert_eq!(shade_from_colorfgbg(""), Shade::Unknown);
}
