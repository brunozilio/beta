use super::*;

#[test]
fn diff_codes_fall_back_to_coloured_text_without_backgrounds() {
    let dark = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
    assert_eq!(dark.diff_codes(Side::Added).line, "48;2;22;58;28");
    assert_eq!(dark.diff_codes(Side::Added).text, None);
    let basic = Theme::new(Level::Ansi16).diff_codes(Side::Removed);
    assert_eq!((basic.line, basic.text), ("", Some("31")));
    assert_eq!(Theme::new(Level::Plain).syntax_code(Kind::Keyword), "");
}
