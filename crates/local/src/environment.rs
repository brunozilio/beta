use sdk::ports;

pub struct Environment;

impl ports::Environment for Environment {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|found| !found.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::Environment;
    use sdk::ports::Environment as _;

    #[test]
    fn a_missing_or_empty_variable_is_absent_and_a_set_one_is_read() {
        assert_eq!(Environment.var("BETA_SURELY_UNSET_VARIABLE"), None);
        assert!(Environment.var("PATH").is_some());
    }
}
