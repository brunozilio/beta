use super::*;

#[test]
fn a_path_becomes_a_file_uri_and_back_with_odd_characters_escaped() {
    let path = "/work/my app/Ação#1.java";
    let uri = from_path(path);
    assert_eq!(uri, "file:///work/my%20app/A%C3%A7%C3%A3o%231.java");
    assert_eq!(to_path(&uri).as_deref(), Some(path));
    assert_eq!(to_path("file:///c%3A/x").as_deref(), Some("/c:/x"));
    assert_eq!(to_path("jdt://contents/rt.jar/String.class"), None);
}

#[test]
fn a_location_is_shown_relative_to_the_workspace_when_it_is_inside() {
    assert_eq!(shown("/work", "file:///work/src/A.java"), "src/A.java");
    assert_eq!(shown("/work/", "file:///work/src/A.java"), "src/A.java");
    assert_eq!(
        shown("/work", "file:///workshop/B.java"),
        "/workshop/B.java"
    );
    assert_eq!(
        shown("/work", "jdt://x/String.class"),
        "jdt://x/String.class"
    );
}
