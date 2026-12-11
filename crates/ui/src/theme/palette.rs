use super::{Level, Shade, Theme};
use crate::mention::Mention;
use crate::syntax::Kind;

const TRUE_DARK: [&str; 7] = [
    "38;2;198;120;221",
    "38;2;152;195;121",
    "38;2;209;154;102",
    "38;2;127;132;142;3",
    "38;2;97;175;239",
    "38;2;229;192;123",
    "38;2;86;182;194",
];

const TRUE_LIGHT: [&str; 7] = [
    "38;2;166;38;164",
    "38;2;80;161;79",
    "38;2;152;104;1",
    "38;2;160;161;167;3",
    "38;2;64;120;242",
    "38;2;193;132;1",
    "38;2;1;132;188",
];

const ANSI256_DARK: [&str; 7] = [
    "38;5;176",
    "38;5;114",
    "38;5;173",
    "38;5;245;3",
    "38;5;75",
    "38;5;180",
    "38;5;73",
];

const ANSI256_LIGHT: [&str; 7] = [
    "38;5;127",
    "38;5;28",
    "38;5;94",
    "38;5;246;3",
    "38;5;27",
    "38;5;136",
    "38;5;31",
];

const ANSI16: [&str; 7] = ["35", "32", "33", "90", "34", "33", "36"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Removed,
    Added,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffCodes {
    pub line: &'static str,
    pub emphasis: &'static str,
    pub mark: &'static str,
    pub text: Option<&'static str>,
}

impl DiffCodes {
    fn text_only(code: &'static str) -> DiffCodes {
        let emphasis = if code.is_empty() { "" } else { "1" };
        DiffCodes {
            line: "",
            emphasis,
            mark: code,
            text: Some(code),
        }
    }
}

impl Theme {
    pub fn syntax_code(&self, kind: Kind) -> &'static str {
        let index = kind as usize;
        let light = self.shade == Shade::Light;
        match (self.level, light) {
            (Level::TrueColor, false) => TRUE_DARK[index],
            (Level::TrueColor, true) => TRUE_LIGHT[index],
            (Level::Ansi256, false) => ANSI256_DARK[index],
            (Level::Ansi256, true) => ANSI256_LIGHT[index],
            (Level::Ansi16, _) => ANSI16[index],
            (Level::Plain, _) => "",
        }
    }

    pub fn chip(&self, kind: Mention, name: &str) -> String {
        let label = format!(
            " {} ",
            super::pad(kind.label(), crate::mention::label_width())
        );
        let name = format!(" {name} ");
        let Some(code) = self.label_code() else {
            return format!("{label}{name}");
        };
        let tag = format!("\x1b[{code};30;1m{label}\x1b[22;39m");
        let body = match self.chip_code() {
            Some(back) => format!("\x1b[{back};{}m{name}\x1b[39m", self.dim_code()),
            None => format!("\x1b[49m{}", self.dim(&name)),
        };
        format!("{tag}{body}\x1b[49m")
    }

    fn chip_code(&self) -> Option<&'static str> {
        match (self.level, self.shade) {
            (Level::TrueColor, Shade::Light) => Some("48;2;222;222;222"),
            (Level::TrueColor, _) => Some("48;2;40;40;40"),
            (Level::Ansi256, Shade::Light) => Some("48;5;253"),
            (Level::Ansi256, _) => Some("48;5;235"),
            _ => None,
        }
    }

    pub(super) fn band_code(&self) -> Option<&'static str> {
        match (self.level, self.shade) {
            (Level::TrueColor, Shade::Light) => Some("48;2;236;236;236"),
            (Level::TrueColor, Shade::Dark) => Some("48;2;55;55;55"),
            (Level::Ansi256, Shade::Light) => Some("48;5;255"),
            (Level::Ansi256, Shade::Dark) => Some("48;5;237"),
            _ => None,
        }
    }

    pub(super) fn shell_band_code(&self) -> Option<&'static str> {
        match (self.level, self.shade) {
            (Level::TrueColor, Shade::Light) => Some("48;2;253;228;241"),
            (Level::TrueColor, Shade::Dark) => Some("48;2;72;30;54"),
            (Level::Ansi256, Shade::Light) => Some("48;5;225"),
            (Level::Ansi256, Shade::Dark) => Some("48;5;53"),
            _ => None,
        }
    }

    fn label_code(&self) -> Option<&'static str> {
        match self.level {
            Level::TrueColor => Some("48;2;154;166;188"),
            Level::Ansi256 => Some("48;5;146"),
            Level::Ansi16 => Some("47"),
            Level::Plain => None,
        }
    }

    pub fn diff_codes(&self, side: Side) -> DiffCodes {
        let light = self.shade == Shade::Light;
        let removed = side == Side::Removed;
        let [line, emphasis, mark] = match (self.level, light, removed) {
            (Level::TrueColor, false, true) => {
                ["48;2;74;22;22", "48;2;130;38;38", "38;2;235;110;110"]
            }
            (Level::TrueColor, false, false) => {
                ["48;2;22;58;28", "48;2;38;108;50", "38;2;110;205;125"]
            }
            (Level::TrueColor, true, true) => {
                ["48;2;255;225;225", "48;2;255;175;175", "38;2;190;40;40"]
            }
            (Level::TrueColor, true, false) => {
                ["48;2;220;250;220", "48;2;160;230;160", "38;2;30;130;50"]
            }
            (Level::Ansi256, false, true) => ["48;5;52", "48;5;88", "38;5;203"],
            (Level::Ansi256, false, false) => ["48;5;22", "48;5;28", "38;5;77"],
            (Level::Ansi256, true, true) => ["48;5;224", "48;5;217", "38;5;160"],
            (Level::Ansi256, true, false) => ["48;5;194", "48;5;157", "38;5;28"],
            (Level::Ansi16, _, true) => return DiffCodes::text_only("31"),
            (Level::Ansi16, _, false) => return DiffCodes::text_only("32"),
            (Level::Plain, _, _) => return DiffCodes::text_only(""),
        };
        DiffCodes {
            line,
            emphasis,
            mark,
            text: None,
        }
    }
}

#[cfg(test)]
mod tests {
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
}
