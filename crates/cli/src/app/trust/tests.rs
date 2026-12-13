use super::needed;
use json::Value;
use sdk::ports::Files;
use testkit::Memory;

#[test]
fn only_a_folder_never_trusted_whose_repositories_bring_something_is_asked() {
    let files = Memory::default();
    files.write("/w/.git/HEAD", "ref: refs/heads/main").unwrap();
    assert!(!needed(&files, &Value::Null, "/w"));
    files
        .write("/w/.agents/settings.json", r#"{"hooks":[]}"#)
        .unwrap();
    assert!(needed(&files, &Value::Null, "/w"));
    let trusted = json::parse(r#"{"trusted_folders":["/w"]}"#).unwrap_or(Value::Null);
    assert!(!needed(&files, &trusted, "/w"));
}
