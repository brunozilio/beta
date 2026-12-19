use super::page;
use std::path::Path;

#[test]
fn every_file_of_the_page_is_embedded_and_served_under_its_own_name() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("page");
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(page(&format!("/{name}")).1, text, "{name}");
    }
    assert!(page("/task/anything").1.contains("<div id=\"app\">"));
}
