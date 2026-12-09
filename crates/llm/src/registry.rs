use crate::antigravity::Antigravity;
use crate::chatgpt::Chatgpt;
use crate::claude::Claude;
use crate::copilot::Copilot;
use crate::grok::Grok;
use crate::kiro::Kiro;
use crate::llamacpp::Llamacpp;
use crate::mlx::Mlx;
use sdk::Provider;

pub fn registry() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(Claude),
        Box::new(Chatgpt),
        Box::new(Copilot),
        Box::new(Grok),
        Box::new(Antigravity),
        Box::new(Kiro),
        Box::new(Llamacpp),
        Box::new(Mlx),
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
            [
                "claude-subscription",
                "openai-subscription",
                "copilot-subscription",
                "grok-subscription",
                "antigravity-subscription",
                "kiro-subscription",
                "llamacpp-local",
                "mlx-local",
            ]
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
