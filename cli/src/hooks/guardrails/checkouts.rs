use sdk::ports::Files;

pub fn checkouts(files: &dyn Files, root: &str) -> Vec<String> {
    let root = files.real(root);
    let inside = files.list(&root).unwrap_or_default();
    let folders = inside.into_iter().filter(|each| each.folder);
    std::iter::once(root.clone())
        .chain(folders.map(|each| each.path))
        .filter(|folder| repository(files, folder))
        .collect()
}

fn repository(files: &dyn Files, folder: &str) -> bool {
    files.exists(&format!("{folder}/.git/HEAD")) || submodule(files, folder)
}

fn submodule(files: &dyn Files, folder: &str) -> bool {
    let pointer = files.read(&format!("{folder}/.git")).unwrap_or_default();
    let Some(gitdir) = pointer.trim().strip_prefix("gitdir:") else {
        return false;
    };
    let gitdir = gitdir.trim().trim_end_matches('/');
    let parent = gitdir.rsplit('/').nth(1);
    gitdir.contains(".git/modules/") && parent != Some("worktrees")
}
