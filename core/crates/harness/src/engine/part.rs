use sdk::Cache;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Main,
    Helper,
}

impl Part {
    pub(super) fn cache(self) -> Cache {
        match self {
            Part::Main => Cache::Long,
            Part::Helper => Cache::Short,
        }
    }

    pub(super) fn key(self, conversation: &str, agent: &str) -> String {
        match self {
            Part::Main => conversation.to_string(),
            Part::Helper => format!("{conversation}-{agent}"),
        }
    }
}

#[cfg(test)]
mod tests;
