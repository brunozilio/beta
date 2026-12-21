use super::listed;
use crate::console::Entry;

#[test]
fn a_model_in_the_menu_carries_its_description_and_one_without_carries_none() {
    let mut fast = sdk::Model::new("claude", "claude-haiku-5-5", "Haiku");
    fast.description = Some("Fastest, for small lookups and summaries".to_string());
    let plain = sdk::Model::new("local", "llama", "Llama");
    assert_eq!(
        listed(&[fast, plain]),
        vec![
            Entry::new(
                "claude:claude-haiku-5-5",
                "Fastest, for small lookups and summaries"
            ),
            Entry::new("local:llama", ""),
        ]
    );
}
