use super::looked;
use crate::testing::{Scratch, programs, repository};

#[test]
fn a_folder_tells_what_it_is_and_where_its_repository_lives() {
    let root = Scratch::new("looked");
    repository(&root.0.join("api"));
    let add = ["git", "remote", "add", "origin", "git@GitHub.com:a/b.git"];
    programs().run(&add, &root.0.join("api"));
    let told = |path: String| looked(&programs(), &path).to_json();
    let whole = told(root.text());
    assert!(
        whole.ends_with(r#""exists":true,"git":false,"host":"","repos":1}"#),
        "{whole}"
    );
    let api = told(format!("{}/api", root.text()));
    assert!(
        api.ends_with(r#""git":true,"host":"github.com","repos":1}"#),
        "{api}"
    );
    assert!(told("nowhere".to_string()).contains(r#""exists":false"#));
}
