use crate::ai_providers::compatible::Compatible;
use crate::ai_providers::kiro::Kiro;
use sdk::Provider;
use std::sync::Arc;

pub fn registry() -> Vec<Arc<dyn Provider>> {
    vec![
        #[cfg(feature = "claude")]
        Arc::new(crate::ai_providers::claude::Claude),
        #[cfg(feature = "chatgpt")]
        Arc::new(crate::ai_providers::chatgpt::Chatgpt),
        #[cfg(feature = "copilot")]
        Arc::new(crate::ai_providers::copilot::Copilot),
        #[cfg(feature = "grok")]
        Arc::new(crate::ai_providers::grok::Grok),
        #[cfg(feature = "antigravity")]
        Arc::new(crate::ai_providers::antigravity::Antigravity),
        Arc::new(Kiro),
        Arc::new(Compatible),
    ]
}

#[cfg(test)]
mod tests {
    use super::registry;

    fn chosen() -> Vec<&'static str> {
        let optional = [
            (cfg!(feature = "claude"), "claude"),
            (cfg!(feature = "chatgpt"), "openai"),
            (cfg!(feature = "copilot"), "copilot"),
            (cfg!(feature = "grok"), "grok"),
            (cfg!(feature = "antigravity"), "antigravity"),
        ];
        let on = optional.into_iter().filter(|(on, _)| *on).map(|(_, id)| id);
        on.chain(["kiro", "compatible"]).collect()
    }

    #[test]
    fn every_provider_built_in_is_listed_once_with_its_own_id_and_settings() {
        let all = registry();
        let mut ids: Vec<&str> = all.iter().map(|each| each.info().id).collect();
        assert_eq!(ids, chosen());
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
