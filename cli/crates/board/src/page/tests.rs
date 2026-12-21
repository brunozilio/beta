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
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(page(&format!("/{name}")).1, text, "{name}");
    }
    assert!(page("/task/anything").1.contains("<div id=\"app\">"));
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
    let index = page("/").1;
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
