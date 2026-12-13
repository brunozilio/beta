use super::*;

fn matches(glob: &str, path: &str) -> bool {
    Glob::new(glob).unwrap().matches(path)
}

#[test]
fn a_name_without_a_slash_matches_at_any_depth() {
    assert!(matches("*.log", "app.log"));
    assert!(matches("*.log", "logs/deep/app.log"));
    assert!(!matches("*.log", "app.log.txt"));
    assert!(matches("build", "module/build"));
}

#[test]
fn a_slash_anchors_the_pattern_to_its_folder() {
    assert!(matches("/build", "build"));
    assert!(!matches("/build", "module/build"));
    assert!(matches("docs/*.md", "docs/a.md"));
    assert!(!matches("docs/*.md", "src/docs/a.md"));
}

#[test]
fn a_single_star_stays_inside_one_folder() {
    assert!(!matches("docs/*.md", "docs/deep/a.md"));
    assert!(matches("a?c", "abc"));
    assert!(!matches("a?c", "a/c"));
}

#[test]
fn double_stars_cross_folders() {
    assert!(matches("**/generated", "generated"));
    assert!(matches("**/generated", "a/b/generated"));
    assert!(matches("src/**/*.java", "src/A.java"));
    assert!(matches("src/**/*.java", "src/main/java/A.java"));
    assert!(matches("out/**", "out/a/b.class"));
    assert!(!matches("out/**", "out"));
}

#[test]
fn classes_braces_and_escapes_are_understood() {
    assert!(matches("[Bb]uild", "Build"));
    assert!(!matches("[!B]uild", "Build"));
    assert!(matches("*.{ts,tsx}", "app/View.tsx"));
    assert!(!matches("*.{ts,tsx}", "app/View.js"));
    assert!(matches("\\#notes", "#notes"));
    assert!(matches("a+b(1).txt", "a+b(1).txt"));
}

#[test]
fn an_unclosed_bracket_is_a_literal_bracket() {
    assert!(matches("[abc", "[abc"));
}
