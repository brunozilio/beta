use super::page;
use crate::page::INDEX;
use std::path::{Path, PathBuf};

fn files() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("page");
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| !path.is_dir())
        .collect();
    found.sort();
    found
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn every_file_of_the_page_is_embedded_and_served_under_its_own_name() {
    for path in files() {
        let name = name(&path);
        if name == "index.html" {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(page(&format!("/{name}")).body, bytes, "{name}");
    }
    let index = String::from_utf8_lossy(page("/task/anything").body).into_owned();
    assert!(index.contains("<div id=\"app\">"));
}

#[test]
fn the_files_are_listed_one_a_line_and_in_order_so_two_changes_seldom_meet() {
    for (file, list) in [
        ("scripts.rs", include_str!("scripts.rs")),
        ("sheets.rs", include_str!("sheets.rs")),
    ] {
        let named = list.lines().filter(|line| line.starts_with("    "));
        let named: Vec<&str> = named.collect();
        assert!(named.len() > 20, "{file}");
        assert!(
            named.iter().all(|line| line.matches('"').count() == 2),
            "{file}"
        );
        assert!(named.is_sorted(), "{file}: keep the names in order");
    }
}

const REFUSED: [&str; 26] = [
    "ad",
    "ads",
    "advert",
    "adverts",
    "analytics",
    "banner",
    "banners",
    "beacon",
    "beacons",
    "counter",
    "event",
    "events",
    "hit",
    "log",
    "logger",
    "logging",
    "logview",
    "metric",
    "metrics",
    "pageview",
    "pixel",
    "stat",
    "stats",
    "telemetry",
    "tracker",
    "tracking",
];

#[test]
fn no_file_has_a_name_that_content_blockers_refuse() {
    let refused = |path: &PathBuf| {
        let name = name(path).to_lowercase();
        let stem = name.rsplit('/').next().unwrap_or(&name);
        let stem = stem.split('.').next().unwrap_or(stem);
        REFUSED.contains(&stem) || stem.split(['-', '_']).any(|word| REFUSED.contains(&word))
    };
    let found: Vec<PathBuf> = files().into_iter().filter(refused).collect();
    assert!(
        found.is_empty(),
        "a content blocker refuses these names and the page stays blank: {found:?}"
    );
}

#[test]
fn each_file_is_served_as_what_it_is() {
    for path in files() {
        let name = name(&path);
        let kind = page(&format!("/{name}")).kind;
        match path.extension().and_then(|extension| extension.to_str()) {
            Some("css") => assert_eq!(kind, "text/css;charset=utf-8", "{name}"),
            Some("js") => assert_eq!(kind, "text/javascript;charset=utf-8", "{name}"),
            _ => assert_eq!(kind, "text/html;charset=utf-8", "{name}"),
        }
    }
}

#[test]
fn the_index_links_every_stylesheet_after_the_base_one() {
    let index = INDEX;
    let base = index.find("href=\"/styles.css\"").unwrap();
    for path in files() {
        let name = name(&path);
        if !name.ends_with(".css") || name == "styles.css" {
            continue;
        }
        let at = index.find(&format!("href=\"/{name}\"")).unwrap_or(0);
        assert!(at > base, "link /{name} in index.html after /styles.css");
    }
}

#[test]
fn the_font_is_served_as_a_font_with_its_licence_beside_it_and_named_by_the_stylesheet() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("page")
        .join("fonts");
    let font = page("/fonts/figtree.woff2");
    let (kind, bytes) = (font.kind, font.body);
    assert_eq!(kind, "font/woff2");
    assert_eq!(bytes, std::fs::read(folder.join("figtree.woff2")).unwrap());
    assert!(bytes.starts_with(b"wOF2"));
    let licence = std::fs::read_to_string(folder.join("OFL.txt")).unwrap();
    assert!(licence.contains("SIL Open Font License, Version 1.1"));
    let styles = String::from_utf8_lossy(page("/styles.css").body).into_owned();
    assert!(styles.contains("url(\"/fonts/figtree.woff2\") format(\"woff2\")"));
    assert_eq!(page("/fonts/OFL.txt").kind, "text/html;charset=utf-8");
}

fn text(path: &str) -> String {
    String::from_utf8_lossy(page(path).body).into_owned()
}

fn root() -> String {
    let index = text("/");
    let at = index.find("/v/").unwrap();
    let rest = &index[at..];
    let end = 3 + rest[3..].find('/').unwrap();
    rest[..end].to_string()
}

#[test]
fn the_page_asks_for_one_stylesheet_that_holds_them_all_in_order() {
    let index = text("/");
    assert_eq!(index.matches("rel=\"stylesheet\"").count(), 1);
    let whole = text(&format!("{}/page.css", root()));
    let mut from = 0;
    for line in INDEX.lines().filter(|line| line.contains("stylesheet")) {
        let path = line.split('"').nth(3).unwrap();
        let sheet = text(path);
        from += whole[from..].find(&sheet).expect(path) + sheet.len();
    }
    assert_eq!(from, whole.len());
}

#[test]
fn what_the_page_loads_lasts_under_its_own_version_and_nowhere_else() {
    let root = root();
    for name in ["app.js", "theme.js", "dom.js", "page.css"] {
        assert!(page(&format!("{root}/{name}")).lasting, "{name}");
        assert!(!page(&format!("/{name}")).lasting, "{name}");
        assert!(
            !page(&format!("/v/0123456789abcdef/{name}")).lasting,
            "{name}"
        );
    }
    assert!(!page("/").lasting && !page(&format!("{root}/nothing")).lasting);
    assert_eq!(page(&format!("{root}/dom.js")).body, page("/dom.js").body);
}
