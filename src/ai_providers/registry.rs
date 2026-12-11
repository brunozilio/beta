use crate::ai_providers::compatible::Compatible;
use crate::ai_providers::kiro::Kiro;
use sdk::Provider;
use std::sync::Arc;

pub fn registry() -> Vec<Arc<dyn Provider>> {
    vec![Arc::new(Kiro), Arc::new(Compatible)]
}

#[cfg(test)]
mod tests {
    use super::registry;

    #[test]
    fn every_provider_built_in_is_listed_once_with_its_own_id_and_settings() {
        let all = registry();
        let mut ids: Vec<&str> = all.iter().map(|each| each.info().id).collect();
        assert_eq!(ids, ["kiro", "compatible"]);
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
        for each in &all {
            let keys: Vec<&str> = each.settings().iter().map(|s| s.key).collect();
            let mut unique = keys.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), keys.len(), "{}", each.info().id);
        }
    }
}
