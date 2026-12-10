use crate::ai_providers::antigravity::Antigravity;
use crate::ai_providers::chatgpt::Chatgpt;
use crate::ai_providers::claude::Claude;
use crate::ai_providers::copilot::Copilot;
use crate::ai_providers::grok::Grok;
use crate::ai_providers::kiro::Kiro;
use sdk::Provider;

pub fn registry() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(Claude),
        Box::new(Chatgpt),
        Box::new(Copilot),
        Box::new(Grok),
        Box::new(Antigravity),
        Box::new(Kiro),
    ]
}

#[cfg(test)]
mod tests {
    use super::registry;

    #[test]
    fn every_provider_is_listed_once_with_its_own_id_and_settings() {
        let all = registry();
        let mut ids: Vec<&str> = all.iter().map(|each| each.info().id).collect();
        assert_eq!(
            ids,
            ["claude", "openai", "copilot", "grok", "antigravity", "kiro",]
        );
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
