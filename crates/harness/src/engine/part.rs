use sdk::Cache;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Main,
    Helper,
    Aside,
}

impl Part {
    pub(super) fn cache(self) -> Cache {
        match self {
            Part::Main => Cache::Long,
            Part::Helper => Cache::Short,
            Part::Aside => Cache::None,
        }
    }

    pub(super) fn key(self, conversation: &str, agent: &str) -> String {
        match self {
            Part::Main => conversation.to_string(),
            Part::Helper => format!("{conversation}-{agent}"),
            Part::Aside => format!("{conversation}-aside"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Part;
    use sdk::Cache;

    #[test]
    fn the_main_conversation_caches_long_helpers_short_and_an_aside_not_at_all() {
        assert_eq!(Part::Main.cache(), Cache::Long);
        assert_eq!(Part::Helper.cache(), Cache::Short);
        assert_eq!(Part::Aside.cache(), Cache::None);
    }

    #[test]
    fn the_main_conversation_is_keyed_by_the_session_and_every_other_call_by_its_own_key() {
        assert_eq!(Part::Main.key("s1", "main"), "s1");
        assert_eq!(Part::Helper.key("s1", "explore"), "s1-explore");
        assert_eq!(Part::Aside.key("s1", "main"), "s1-aside");
    }
}
