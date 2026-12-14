use super::{Kept, keep, of};
use sdk::ports::Environment;
use testkit::{Memory, Shelf};

#[test]
fn kept_values_are_read_back_by_connector_and_come_before_the_environment() {
    let vault = Shelf::default();
    assert_eq!(of(&vault, "jira"), Ok(Vec::new()));
    let values = vec![("JIRA_TOKEN".to_string(), "typed".to_string())];
    keep(&vault, "jira", &values).unwrap();
    assert_eq!(of(&vault, "jira"), Ok(values.clone()));
    let env = Memory::default();
    env.set_var("JIRA_TOKEN", "set");
    env.set_var("JIRA_USER", "ana");
    let kept = Kept { env: &env, values };
    assert_eq!(kept.var("JIRA_TOKEN").as_deref(), Some("typed"));
    assert_eq!(kept.var("JIRA_USER").as_deref(), Some("ana"));
    assert_eq!(kept.var("NOPE"), None);
}
