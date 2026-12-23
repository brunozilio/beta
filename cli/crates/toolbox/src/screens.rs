const ENDINGS: [&str; 11] = [
    ".tsx", ".jsx", ".vue", ".svelte", ".astro", ".html", ".htm", ".css", ".scss", ".sass", ".less",
];
const ASIDE: [&str; 4] = ["test", "tests", "__tests__", "__snapshots__"];
const MARKS: [&str; 3] = [".test.", ".spec.", ".stories."];

pub fn screen(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let (folders, name) = lower.rsplit_once('/').unwrap_or(("", &lower));
    ENDINGS.iter().any(|ending| name.ends_with(ending))
        && !MARKS.iter().any(|mark| name.contains(mark))
        && !folders.split('/').any(|folder| ASIDE.contains(&folder))
}

#[cfg(test)]
mod tests;
