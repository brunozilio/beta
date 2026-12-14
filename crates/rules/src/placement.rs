use std::path::Path;

const TEST_MARK: &str = "#[cfg(test)]";
const TEST_ONLY_FILES: [&str; 2] = ["tests.rs", "testing.rs"];
const TEST_ONLY_SUFFIX: &str = "_tests.rs";
const TEST_ONLY_FOLDERS: [&str; 2] = ["tests", "testkit"];

pub const FILE_LINES: usize = 300;

fn opens_a_module(item: &str) -> bool {
    let item = item.trim();
    let named = item
        .strip_prefix("pub(crate) ")
        .or_else(|| item.strip_prefix("pub "))
        .unwrap_or(item);
    named.starts_with("mod ") && named.contains('{')
}

pub fn holds_tests_inline(source: &str) -> bool {
    source.match_indices(TEST_MARK).any(|(start, _)| {
        let item = source[start + TEST_MARK.len()..]
            .trim_start()
            .lines()
            .next()
            .unwrap_or("");
        opens_a_module(item)
    })
}

pub fn test_only(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let named = name.is_some_and(|name| {
        TEST_ONLY_FILES.contains(&name.as_str()) || name.ends_with(TEST_ONLY_SUFFIX)
    });
    named
        || path.parent().is_some_and(|folder| {
            folder.components().any(|part| {
                TEST_ONLY_FOLDERS
                    .iter()
                    .any(|each| part.as_os_str() == *each)
            })
        })
}

#[cfg(test)]
mod tests;
