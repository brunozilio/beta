use super::page;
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
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(page(&format!("/{name}")).1, bytes, "{name}");
    }
    let index = String::from_utf8_lossy(page("/task/anything").1).into_owned();
    assert!(index.contains("<div id=\"app\">"));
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
        let kind = page(&format!("/{name}")).0;
        match path.extension().and_then(|extension| extension.to_str()) {
            Some("css") => assert_eq!(kind, "text/css;charset=utf-8", "{name}"),
            Some("js") => assert_eq!(kind, "text/javascript;charset=utf-8", "{name}"),
            _ => assert_eq!(kind, "text/html;charset=utf-8", "{name}"),
        }
    }
}

#[test]
fn the_index_links_every_stylesheet_after_the_base_one() {
    let index = String::from_utf8_lossy(page("/").1).into_owned();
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
    let (kind, bytes) = page("/fonts/figtree.woff2");
    assert_eq!(kind, "font/woff2");
    assert_eq!(bytes, std::fs::read(folder.join("figtree.woff2")).unwrap());
    assert!(bytes.starts_with(b"wOF2"));
    let licence = std::fs::read_to_string(folder.join("OFL.txt")).unwrap();
    assert!(licence.contains("SIL Open Font License, Version 1.1"));
    let styles = String::from_utf8_lossy(page("/styles.css").1).into_owned();
    assert!(styles.contains("url(\"/fonts/figtree.woff2\") format(\"woff2\")"));
    assert_eq!(page("/fonts/OFL.txt").0, "text/html;charset=utf-8");
}
