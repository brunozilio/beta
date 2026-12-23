use crate::tools::environment::harmless;
use sdk::ports::Environment;

pub struct Unlent<'a> {
    pub real: &'a dyn Environment,
    pub lent: Option<Vec<String>>,
}

impl Environment for Unlent<'_> {
    fn var(&self, name: &str) -> Option<String> {
        let open = self
            .lent
            .as_ref()
            .is_none_or(|lent| harmless(name) || lent.iter().any(|each| each == name));
        self.real.var(name).filter(|_| open)
    }
}
