mod dialect;
mod languages;
mod scan;

use std::ops::Range;

pub use languages::language;
pub use scan::spans;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    String,
    Number,
    Comment,
    Function,
    Type,
    Constant,
}

pub type Span = (Range<usize>, Kind);

pub struct Lang {
    keywords: &'static [&'static str],
    types: &'static [&'static str],
    line_comments: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    quotes: &'static [&'static str],
    multiline: &'static [&'static str],
    dialect: Dialect,
    any_case: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialect {
    Plain,
    Rust,
    Markup,
    Keys,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    close: Option<&'static str>,
    comment: bool,
    raw: bool,
}

#[cfg(test)]
mod tests;
