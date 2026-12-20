pub const AREAS: [&str; 10] = [
    "ui_terminal",
    "ui_screens",
    "commands_services",
    "commands_views",
    "cli",
    "board",
    "core_board",
    "core_harness",
    "core_domain",
    "core_adapters",
];

macro_rules! files {
    ($folder:literal) => {
        [
            include_str!(concat!($folder, "/ui_terminal.tsv")),
            include_str!(concat!($folder, "/ui_screens.tsv")),
            include_str!(concat!($folder, "/commands_services.tsv")),
            include_str!(concat!($folder, "/commands_views.tsv")),
            include_str!(concat!($folder, "/cli.tsv")),
            include_str!(concat!($folder, "/board.tsv")),
            include_str!(concat!($folder, "/core_board.tsv")),
            include_str!(concat!($folder, "/core_harness.tsv")),
            include_str!(concat!($folder, "/core_domain.tsv")),
            include_str!(concat!($folder, "/core_adapters.tsv")),
        ]
    };
}

pub struct Language {
    pub name: &'static str,
    stems: &'static [&'static str],
    pub codes: &'static [&'static str],
    pub files: [&'static str; AREAS.len()],
}

pub const LANGUAGES: [Language; 5] = [
    Language {
        name: "Portuguese",
        stems: &["portug", "brazil", "brasil"],
        codes: &["pt"],
        files: files!("portuguese"),
    },
    Language {
        name: "Spanish",
        stems: &["spanish", "españ", "espan", "castell"],
        codes: &["es"],
        files: files!("spanish"),
    },
    Language {
        name: "French",
        stems: &["french", "franç", "franc"],
        codes: &["fr"],
        files: files!("french"),
    },
    Language {
        name: "German",
        stems: &["german", "deutsch"],
        codes: &["de"],
        files: files!("german"),
    },
    Language {
        name: "Italian",
        stems: &["italian", "italiano"],
        codes: &["it"],
        files: files!("italian"),
    },
];

pub fn find(name: &str) -> Option<usize> {
    let name = name.trim().to_lowercase();
    let code = name.split(['-', '_']).next().unwrap_or_default();
    LANGUAGES.iter().position(|language| {
        language.stems.iter().any(|stem| name.contains(stem))
            || (code.len() == 2 && language.codes.contains(&code) && name.len() <= 5)
    })
}

#[cfg(test)]
mod tests;
