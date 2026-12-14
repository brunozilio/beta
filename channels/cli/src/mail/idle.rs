use super::{Letter, Mail, checked};

impl Mail<'_> {
    fn watchers(&self, id: &str) -> String {
        format!("{}/agents/idle/{id}", self.home)
    }

    pub fn watch_idle(&self, target: &str, watcher: &str) -> Result<(), String> {
        let path = format!(
            "{}/{}.json",
            self.watchers(checked(target)?),
            checked(watcher)?
        );
        self.files.write(&path, "{}")
    }

    pub fn idle(&self, id: &str, state: &str, name: &str) {
        let Ok(id) = checked(id) else {
            return;
        };
        for path in self.json_files(&self.watchers(id)) {
            let watcher = path
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .trim_end_matches(".json");
            let letter = Letter {
                from: id.to_string(),
                text: format!("Session {id} {state}. You asked to hear it once."),
                outside: false,
            };
            let _ = self.send(&letter, watcher, name);
            let _ = self.files.remove(&path);
        }
    }
}
