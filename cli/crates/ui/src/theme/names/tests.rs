use super::{LEVELS, SHADES, Theme};

#[test]
fn a_theme_crosses_by_name_and_comes_back_the_same() {
    for (_, level) in LEVELS {
        for (_, shade) in SHADES {
            let theme = Theme::new(level).with_shade(shade);
            let (level, shade) = theme.names();
            let back = Theme::named(level, shade);
            assert_eq!(back.names(), theme.names());
        }
    }
    assert_eq!(Theme::named("neon", "pink").names(), ("ansi16", "unknown"));
}
