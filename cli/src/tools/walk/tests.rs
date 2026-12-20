use super::*;
use testkit::Memory;

#[test]
fn workspace_files_are_listed_relative_to_the_root() {
    let disk = Memory::default();
    for path in ["/work/README.md", "/elsewhere/x.rs"] {
        disk.write(path, "").unwrap();
    }
    assert_eq!(workspace_files(&disk, "/work").unwrap(), vec!["README.md"]);
}

#[test]
fn a_search_from_the_checkout_skips_the_worktrees_and_one_from_inside_sees_them() {
    let disk = Memory::default();
    for path in [
        "/work/src/main.rs",
        &toolbox::brand::fill("/work/{folder}/worktrees/ABC-1/src/main.rs"),
    ] {
        disk.write(path, "").unwrap();
    }
    let paths = |folder: &str| -> Vec<String> {
        let found = walk(&disk, "/work", folder, 9).unwrap();
        found.into_iter().map(|entry| entry.path).collect()
    };
    assert_eq!(paths("/work"), vec!["/work/src", "/work/src/main.rs"]);
    assert!(
        paths(&toolbox::brand::fill("/work/{folder}/worktrees/ABC-1")).contains(
            &toolbox::brand::fill("/work/{folder}/worktrees/ABC-1/src/main.rs")
        )
    );
}

#[test]
fn the_files_to_read_leave_out_folders_and_files_that_hold_credentials() {
    let disk = Memory::default();
    for path in [
        "/work/src/main.rs",
        "/work/.env",
        "/work/.env.sample",
        "/work/deploy/server.key",
        "/work/.ssh/config",
    ] {
        disk.write(path, "").unwrap();
    }
    let found = readable(&disk, "/work", "/work", 9).unwrap();
    let paths: Vec<String> = found.into_iter().map(|entry| entry.path).collect();
    assert_eq!(paths, vec!["/work/.env.sample", "/work/src/main.rs"]);
}

fn paths_under(disk: &Memory, folder: &str) -> Vec<String> {
    let found = walk(disk, "/work", folder, 9).unwrap();
    found.into_iter().map(|entry| entry.path).collect()
}

#[test]
fn the_gitignore_files_hide_what_they_name_and_nested_ones_add_rules() {
    let disk = Memory::default();
    for (path, text) in [
        ("/work/.gitignore", "build/\n*.log\n"),
        ("/work/app/.gitignore", "generated\n"),
        ("/work/app/Main.java", ""),
        ("/work/app/build/Main.class", ""),
        ("/work/app/generated/Api.java", ""),
        ("/work/app/run.log", ""),
        ("/work/web/generated/api.ts", ""),
    ] {
        disk.write(path, text).unwrap();
    }
    assert_eq!(
        paths_under(&disk, "/work"),
        vec![
            "/work/.gitignore",
            "/work/app",
            "/work/app/.gitignore",
            "/work/app/Main.java",
            "/work/web",
            "/work/web/generated",
            "/work/web/generated/api.ts",
        ]
    );
}

#[test]
fn a_search_inside_a_subfolder_still_follows_the_rules_above_it() {
    let disk = Memory::default();
    for (path, text) in [
        ("/work/.gitignore", "*.class\n"),
        ("/work/app/src/A.java", ""),
        ("/work/app/src/A.class", ""),
    ] {
        disk.write(path, text).unwrap();
    }
    assert_eq!(
        paths_under(&disk, "/work/app/src"),
        vec!["/work/app/src/A.java"]
    );
}

#[test]
fn a_file_with_a_nul_byte_looks_binary() {
    assert!(looks_binary("PK\u{3}\u{4}\0\0"));
    assert!(!looks_binary("plain text\n"));
}

fn linked() -> crate::tools::testing::Links {
    let links = crate::tools::testing::Links::default();
    for (path, text) in [
        ("/work/sub/a.txt", "plain"),
        ("/work/.env", "K=dummy"),
        ("/work/docs/guide.md", "guide"),
        ("/outside/secret.txt", "dummy-value"),
    ] {
        links.disk.write(path, text).unwrap();
    }
    links.link("/work/sub/peek", "/outside");
    links.link("/work/sub/notes.txt", "/outside/secret.txt");
    links.link("/work/sub/sample-config", "/work/.env");
    links.link("/work/sub/guide.md", "/work/docs/guide.md");
    links
}

#[test]
fn a_walk_never_descends_into_a_linked_folder() {
    let links = linked();
    let found = walk(&links, "/work", "/work/sub", 9).unwrap();
    let paths: Vec<String> = found.into_iter().map(|entry| entry.path).collect();
    assert!(paths.contains(&"/work/sub/peek".to_string()), "{paths:?}");
    assert!(
        !paths.iter().any(|path| path.contains("secret")),
        "{paths:?}"
    );
}

#[test]
fn the_files_to_read_leave_out_links_that_leave_the_folder_or_land_on_credentials() {
    let links = linked();
    let found = readable(&links, "/work", "/work/sub", 9).unwrap();
    let paths: Vec<String> = found.into_iter().map(|entry| entry.path).collect();
    assert_eq!(paths, vec!["/work/sub/a.txt"]);
}

#[test]
fn a_link_that_stays_in_the_folder_is_read_once_at_its_real_place() {
    let links = linked();
    let found = readable(&links, "/work", "/work", 9).unwrap();
    let paths: Vec<String> = found.into_iter().map(|entry| entry.path).collect();
    assert_eq!(paths, vec!["/work/docs/guide.md", "/work/sub/a.txt"]);
}
