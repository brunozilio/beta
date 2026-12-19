use super::{all, carried};

#[test]
fn only_a_build_with_the_bundled_feature_carries_archives() {
    assert_eq!(carried().is_empty(), !cfg!(feature = "bundled"));
    let languages: Vec<&str> = all().iter().map(|bundle| bundle.language).collect();
    assert_eq!(languages, vec!["java", "python", "typescript"]);
}

#[test]
fn a_bundle_names_the_file_ending_it_serves_in_any_case() {
    let typescript = all()[2];
    assert_eq!(typescript.extension("src/App.TSX"), Some(".tsx"));
    assert_eq!(typescript.extension("src/app.mjs"), Some(".mjs"));
    assert_eq!(typescript.extension("README.md"), None);
}
