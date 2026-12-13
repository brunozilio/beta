//! The terminal's palette (One Dark / One Light, `crates/ui/src/theme/palette.rs`)
//! with the surfaces a window needs.

use gpui::{Hsla, Rgba, rgb};

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub background: Rgba,
    pub surface: Rgba,
    pub raised: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub dim: Rgba,
    pub accent: Rgba,
    pub green: Rgba,
    pub orange: Rgba,
    pub blue: Rgba,
    pub yellow: Rgba,
    pub cyan: Rgba,
    pub red: Rgba,
    pub added: Rgba,
    pub removed: Rgba,
}

pub const MONO: &str = "Menlo";
/// The window's text size; the editor's mouse math depends on it.
pub const TEXT_SIZE: f32 = 14.;
pub const SANS: &str = ".SystemUIFont";

impl Theme {
    pub fn dark() -> Theme {
        Theme {
            background: rgb(0x1e2127),
            surface: rgb(0x21252b),
            raised: rgb(0x2c313a),
            border: rgb(0x3a3f4b),
            text: rgb(0xabb2bf),
            dim: rgb(0x7f848e),
            accent: rgb(0xc678dd),
            green: rgb(0x98c379),
            orange: rgb(0xd19a66),
            blue: rgb(0x61afef),
            yellow: rgb(0xe5c07b),
            cyan: rgb(0x56b6c2),
            red: rgb(0xe06c75),
            added: rgb(0x2b3a2e),
            removed: rgb(0x3f2a2e),
        }
    }

    pub fn light() -> Theme {
        Theme {
            background: rgb(0xfafafa),
            surface: rgb(0xf0f0f1),
            raised: rgb(0xe5e5e6),
            border: rgb(0xd4d4d6),
            text: rgb(0x383a42),
            dim: rgb(0xa0a1a7),
            accent: rgb(0xa626a4),
            green: rgb(0x50a14f),
            orange: rgb(0x986801),
            blue: rgb(0x4078f2),
            yellow: rgb(0xc18401),
            cyan: rgb(0x0184bc),
            red: rgb(0xe45649),
            added: rgb(0xe3f2e1),
            removed: rgb(0xf8e1df),
        }
    }

    pub fn faint(color: Rgba) -> Hsla {
        let mut faint: Hsla = color.into();
        faint.a = 0.15;
        faint
    }
}
