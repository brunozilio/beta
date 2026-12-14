use super::all;

#[test]
fn every_guardrail_has_its_own_name() {
    let mut names: Vec<&str> = all(Vec::new(), &json::Value::Null, "/home/me")
        .iter()
        .map(|each| each.name())
        .collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
}
