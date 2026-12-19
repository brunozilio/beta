use super::summary;

#[test]
fn summaries_are_checked_and_extracted() {
    assert_eq!(summary("<summary> ok </summary>"), Ok("ok".to_string()));
    assert_eq!(
        summary("<analysis>a</analysis>plain"),
        Ok("plain".to_string())
    );
    assert!(summary("<analysis>only thinking").is_err());
    assert!(summary("<summary>").is_err());
    assert!(summary("<analysis>a</analysis>").is_err());
}
