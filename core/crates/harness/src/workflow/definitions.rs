use runtime::workflow::check_all;
use sdk::workflow::Definition;

#[derive(Debug, Clone, Default)]
pub struct Definitions {
    held: Vec<Definition>,
}

impl Definitions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, definitions: Vec<Definition>) -> Result<(), String> {
        let mut fresh: Vec<Definition> = Vec::new();
        for definition in definitions {
            match self.get(&definition.name, definition.version) {
                Some(held) if *held == definition => {}
                Some(_) => {
                    return Err(format!(
                        "{} version {} is already registered with other content; raise the version to register a change",
                        definition.name, definition.version
                    ));
                }
                None => fresh.push(definition),
            }
        }
        let mut all = self.held.clone();
        all.extend(fresh.iter().cloned());
        check_all(&all)?;
        self.held.extend(fresh);
        Ok(())
    }

    pub fn get(&self, name: &str, version: u32) -> Option<&Definition> {
        let mut found = self.held.iter();
        found.find(|held| held.name == name && held.version == version)
    }

    pub fn latest(&self, name: &str) -> Option<&Definition> {
        let named = self.held.iter().filter(|held| held.name == name);
        named.max_by_key(|held| held.version)
    }

    pub fn all(&self) -> &[Definition] {
        &self.held
    }
}

#[cfg(test)]
mod tests;
