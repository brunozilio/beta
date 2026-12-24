use super::{all, carried};

#[test]
fn only_a_build_with_the_bundled_feature_carries_archives() {
    assert_eq!(carried().is_empty(), !cfg!(feature = "bundled"));
    let languages: Vec<&str> = all().iter().map(|bundle| bundle.language).collect();
    assert_eq!(languages, vec!["java", "python", "typescript"]);
}
