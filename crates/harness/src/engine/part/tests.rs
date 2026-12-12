use super::Part;
use sdk::Cache;

#[test]
fn the_main_conversation_caches_long_and_helpers_short() {
    assert_eq!(Part::Main.cache(), Cache::Long);
    assert_eq!(Part::Helper.cache(), Cache::Short);
}

#[test]
fn the_main_conversation_is_keyed_by_the_session_and_a_helper_by_its_own_key() {
    assert_eq!(Part::Main.key("s1", "main"), "s1");
    assert_eq!(Part::Helper.key("s1", "explore"), "s1-explore");
}
