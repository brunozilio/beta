mod blocks;
mod calls;
mod palette;
mod text;
mod wrap;

pub use blocks::{TodoLine, TodoStatus, box_text, echo, echo_with, frame, todo_lines};
pub use calls::{branch, call_fields, call_label, call_line, result_full, result_preview};
pub use palette::{DiffCodes, Side};
pub use sys::figures::{format_tokens, plural};
use sys::tr;
pub use text::{clip, fit, highlight, pad, spread, strip, width, window_around};
pub use wrap::{fold, hang, wrap};

#[cfg(target_os = "macos")]
pub const BULLET: &str = "⏺";
#[cfg(not(target_os = "macos"))]
pub const BULLET: &str = "●";
#[cfg(target_os = "macos")]
pub const QUEUED: &str = "⏵";
#[cfg(not(target_os = "macos"))]
pub const QUEUED: &str = "▸";
#[cfg(target_os = "macos")]
const SUBSTITUTES: [(char, &str); 0] = [];
#[cfg(not(target_os = "macos"))]
const SUBSTITUTES: [(char, &str); 3] = [('⏵', "▸"), ('⏸', "▌▌"), ('⏺', "●")];
pub const BRANCH: &str = "⎿";
pub const BRANCH_INDENT: usize = 5;
pub const STAR: &str = "✻";
pub const POINTER: &str = "❯";
pub const SHELL: &str = "!";
const ESC: char = '\x1b';
const RESET: &str = "\x1b[0m";
const SELECT_ON: &str = "\x1b[0m\x1b[7m";
const LINK_ON: &str = "\x1b]8;";
const LINK_OFF: &str = "\x1b]8;;\x1b\\";

pub fn drawable(text: &str) -> String {
    SUBSTITUTES
        .iter()
        .fold(text.to_string(), |text, (glyph, substitute)| {
            text.replace(*glyph, substitute)
        })
}

pub fn expand_hint() -> &'static str {
    tr!("(click or ctrl+o to expand)")
}

pub fn counted(count: usize, one: &str, many: &str) -> String {
    match count {
        1 => one.to_string(),
        count => sys::words::fill(many, &[&count]),
    }
}

pub fn line_count(count: usize) -> String {
    counted(count, tr!("1 line"), tr!("{} lines"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Plain,
    Ansi16,
    Ansi256,
    TrueColor,
}

pub fn level(interactive: bool, no_color: bool, term: &str, colorterm: &str) -> Level {
    if !interactive || no_color || term == "dumb" {
        Level::Plain
    } else if colorterm == "truecolor" || colorterm == "24bit" {
        Level::TrueColor
    } else if term.contains("256color") {
        Level::Ansi256
    } else {
        Level::Ansi16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Dim,
    Accent,
    Shell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shade {
    Unknown,
    Light,
    Dark,
}

pub fn shade_from_colorfgbg(value: &str) -> Shade {
    match value
        .rsplit(';')
        .next()
        .and_then(|bg| bg.parse::<u8>().ok())
    {
        Some(7 | 15) => Shade::Light,
        Some(0..=6 | 8) => Shade::Dark,
        _ => Shade::Unknown,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    level: Level,
    shade: Shade,
}

impl Theme {
    pub fn new(level: Level) -> Theme {
        Theme {
            level,
            shade: Shade::Unknown,
        }
    }

    pub fn with_shade(self, shade: Shade) -> Theme {
        Theme { shade, ..self }
    }

    pub fn band(&self, text: &str, columns: usize) -> String {
        self.banded(self.band_code(), text, columns)
    }

    pub fn shell_band(&self, text: &str, columns: usize) -> String {
        self.banded(self.shell_band_code(), text, columns)
    }

    fn banded(&self, code: Option<&str>, text: &str, columns: usize) -> String {
        match code {
            Some(code) => {
                let inner = pad(text, columns).replace("\x1b[49m", &format!("\x1b[{code}m"));
                self.sgr(code, "49", &inner)
            }
            None => text.to_string(),
        }
    }

    fn sgr(&self, open: &str, close: &str, text: &str) -> String {
        if self.level == Level::Plain {
            return text.to_string();
        }
        format!("\x1b[{open}m{text}\x1b[{close}m")
    }

    pub fn accent(&self, text: &str) -> String {
        match self.level {
            Level::TrueColor => self.sgr("38;2;215;119;87", "39", text),
            Level::Ansi256 => self.sgr("38;5;173", "39", text),
            Level::Ansi16 | Level::Plain => self.sgr("33", "39", text),
        }
    }

    pub fn dim(&self, text: &str) -> String {
        match self.level {
            Level::TrueColor => self.sgr("38;2;140;140;140", "39", text),
            Level::Ansi256 => self.sgr("38;5;245", "39", text),
            Level::Ansi16 | Level::Plain => self.sgr("2", "22", text),
        }
    }

    pub fn bold(&self, text: &str) -> String {
        self.sgr("1", "22", text)
    }

    pub fn glow(&self, strength: usize, text: &str) -> String {
        let true_color = [
            "38;2;72;52;46",
            "38;2;118;74;60",
            "38;2;166;97;73",
            "38;2;215;119;87",
        ];
        let indexed = ["38;5;237", "38;5;95", "38;5;131", "38;5;173"];
        let at = strength.min(true_color.len() - 1);
        match self.level {
            Level::TrueColor => self.sgr(true_color[at], "39", text),
            Level::Ansi256 => self.sgr(indexed[at], "39", text),
            Level::Ansi16 if at + 1 == true_color.len() => self.accent(text),
            Level::Ansi16 | Level::Plain => self.dim(text),
        }
    }

    pub fn inverse(&self, text: &str) -> String {
        self.sgr("7", "27", text)
    }

    pub fn italic(&self, text: &str) -> String {
        self.sgr("3", "23", text)
    }

    pub fn shell(&self, text: &str) -> String {
        match self.level {
            Level::TrueColor => self.sgr("38;2;253;93;177", "39", text),
            Level::Ansi256 => self.sgr("38;5;205", "39", text),
            Level::Ansi16 | Level::Plain => self.sgr("35", "39", text),
        }
    }

    pub fn mode(&self, name: &str, text: &str) -> String {
        let light = self.shade == Shade::Light;
        let (true_color, indexed, basic) = match (name, light) {
            ("accept_edits", false) => ("38;2;175;135;255", "38;5;141", "35"),
            ("accept_edits", true) => ("38;2;135;0;255", "38;5;93", "35"),
            ("plan", false) => ("38;2;72;150;140", "38;5;66", "36"),
            ("plan", true) => ("38;2;0;102;102", "38;5;23", "36"),
            ("bypass", false) => ("38;2;255;107;128", "38;5;204", "31"),
            ("bypass", true) => ("38;2;171;43;63", "38;5;124", "31"),
            _ => return self.accent(text),
        };
        match self.level {
            Level::TrueColor => self.sgr(true_color, "39", text),
            Level::Ansi256 => self.sgr(indexed, "39", text),
            Level::Ansi16 | Level::Plain => self.sgr(basic, "39", text),
        }
    }

    pub fn red(&self, text: &str) -> String {
        self.sgr("31", "39", text)
    }

    pub fn green(&self, text: &str) -> String {
        self.sgr("32", "39", text)
    }

    pub fn colored(&self) -> bool {
        self.level != Level::Plain
    }

    pub fn dim_code(&self) -> &'static str {
        match self.level {
            Level::TrueColor => "38;2;140;140;140",
            Level::Ansi256 => "38;5;245",
            Level::Ansi16 => "2",
            Level::Plain => "",
        }
    }

    pub fn cyan(&self, text: &str) -> String {
        self.sgr("36", "39", text)
    }

    pub fn blue_bright(&self, text: &str) -> String {
        self.sgr("94", "39", text)
    }

    pub fn thought(&self, text: &str) -> String {
        self.italic(&self.dim(text))
    }

    pub fn link(&self, url: &str) -> String {
        if self.level == Level::Plain || url.chars().any(char::is_control) {
            return url.to_string();
        }
        let id = url.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        format!("{LINK_ON}id={id:x};{url}\x1b\\{url}{LINK_OFF}")
    }

    pub fn tone(&self, tone: Tone, text: &str) -> String {
        match tone {
            Tone::Dim => self.dim(text),
            Tone::Accent => self.accent(text),
            Tone::Shell => self.shell(text),
        }
    }
}

#[cfg(test)]
mod tests {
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
}
