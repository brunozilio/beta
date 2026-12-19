use super::{Level, Shade, Theme};

const LEVELS: [(&str, Level); 4] = [
    ("plain", Level::Plain),
    ("ansi16", Level::Ansi16),
    ("ansi256", Level::Ansi256),
    ("truecolor", Level::TrueColor),
];
const SHADES: [(&str, Shade); 3] = [
    ("unknown", Shade::Unknown),
    ("light", Shade::Light),
    ("dark", Shade::Dark),
];

impl Theme {
    pub fn names(&self) -> (&'static str, &'static str) {
        let level = LEVELS.iter().find(|(_, level)| *level == self.level);
        let shade = SHADES.iter().find(|(_, shade)| *shade == self.shade);
        (
            level.map_or("", |(name, _)| name),
            shade.map_or("", |(name, _)| name),
        )
    }

    pub fn named(level: &str, shade: &str) -> Theme {
        let level = LEVELS.iter().find(|(name, _)| *name == level);
        let shade = SHADES.iter().find(|(name, _)| *name == shade);
        Theme::new(level.map_or(Level::Ansi16, |(_, level)| *level))
            .with_shade(shade.map_or(Shade::Unknown, |(_, shade)| *shade))
    }
}

#[cfg(test)]
mod tests;
