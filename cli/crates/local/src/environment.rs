use sdk::ports;

pub struct Environment;

impl ports::Environment for Environment {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|found| !found.is_empty())
    }
}

#[cfg(test)]
mod tests;
