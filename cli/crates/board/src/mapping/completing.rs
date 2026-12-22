use super::checked::Map;
use std::collections::HashSet;

fn whole(file: &str, changed: &HashSet<&str>, folders: &[String]) -> Option<String> {
    if changed.contains(file) {
        return None;
    }
    let named = folders.iter().filter(|folder| !folder.is_empty());
    let named = named.map(|folder| format!("{folder}/{file}"));
    let mut found = named.filter(|path| changed.contains(path.as_str()));
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

pub fn completed(map: &mut Map, changed: &[(String, String)], folders: &[String]) {
    let changed: HashSet<&str> = changed.iter().map(|(path, _)| path.as_str()).collect();
    let all = map.clusters.iter().flat_map(|cluster| &cluster.files);
    let mut taken: HashSet<String> = all.cloned().collect();
    for cluster in &mut map.clusters {
        cluster.files.retain_mut(|file| {
            let Some(path) = whole(file, &changed, folders) else {
                return true;
            };
            file.clone_from(&path);
            taken.insert(path)
        });
    }
}
