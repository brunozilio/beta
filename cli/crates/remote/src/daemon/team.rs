use std::fs;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Team {
    pub private: bool,
    pub folders: Vec<String>,
}

fn real(folder: &str) -> Option<String> {
    let found = fs::canonicalize(folder).ok()?;
    Some(found.to_string_lossy().into_owned())
}

impl Team {
    pub fn holds(&self, folder: &str) -> bool {
        let Some(folder) = real(folder) else {
            return false;
        };
        let mut held = self.folders.iter().filter_map(|each| real(each));
        held.any(|each| {
            let rest = folder.strip_prefix(each.trim_end_matches('/'));
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    }

    pub fn offered(&self) -> Vec<String> {
        let mut found = Vec::new();
        for folder in &self.folders {
            found.push(folder.clone());
            let inside = fs::read_dir(folder).into_iter().flatten().flatten();
            let names = inside
                .filter(|each| each.path().is_dir())
                .filter(|each| !each.file_name().to_string_lossy().starts_with('.'));
            found.extend(names.map(|each| each.path().to_string_lossy().into_owned()));
        }
        found.sort();
        found.dedup();
        found
    }
}

#[cfg(test)]
mod tests;
