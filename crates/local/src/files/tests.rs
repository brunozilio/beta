use super::*;
use crate::testing::Folder;
use ports::Files as _;
use std::os::unix::fs::PermissionsExt;

#[test]
fn a_private_file_is_left_readable_by_its_owner_alone_even_when_it_was_open_before() {
    let folder = Folder::new("files-private");
    let path = folder.join("grants.json");
    Files.write(&path, "{}").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    Files.write_private(&path, "{\"a\":1}").unwrap();
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert_eq!(Files.read(&path).unwrap(), "{\"a\":1}");
}

#[test]
fn a_written_file_reads_back_and_creates_its_parent_folders() {
    let folder = Folder::new("files-round");
    let path = folder.join("a/b/c.txt");
    Files.write(&path, "hello").unwrap();
    assert_eq!(Files.read(&path).unwrap(), "hello");
    assert!(Files.exists(&path));
}

#[test]
fn the_real_path_follows_links_even_for_a_file_that_does_not_exist_yet() {
    let folder = Folder::new("files-real");
    let outside = Folder::new("files-real-outside");
    Files.write(&folder.join("inside/a.txt"), "x").unwrap();
    std::os::unix::fs::symlink(outside.text(), folder.join("link")).unwrap();
    let root = Files.real(&folder.text());
    assert_eq!(
        Files.real(&folder.join("inside/a.txt")),
        format!("{root}/inside/a.txt")
    );
    assert_eq!(
        Files.real(&folder.join("inside/new/b.txt")),
        format!("{root}/inside/new/b.txt")
    );
    let escaped = Files.real(&folder.join("link/secret.txt"));
    assert_eq!(
        escaped,
        format!("{}/secret.txt", Files.real(&outside.text()))
    );
    assert!(!escaped.starts_with(&root));
}

#[test]
fn append_adds_to_the_end_and_creates_the_file() {
    let folder = Folder::new("files-append");
    let path = folder.join("log/x.txt");
    Files.append(&path, "one ").unwrap();
    Files.append(&path, "two").unwrap();
    assert_eq!(Files.read(&path).unwrap(), "one two");
}

#[test]
fn bytes_that_are_not_text_are_written_as_they_are() {
    let folder = Folder::new("files-bytes");
    let path = folder.join("deep/archive.tar.gz");
    Files.write_bytes(&path, &[0x1f, 0x8b, 0xff, 0x00]).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), vec![0x1f, 0x8b, 0xff, 0x00]);
}

#[test]
fn list_shows_one_level_sorted_with_the_folder_flag() {
    let folder = Folder::new("files-list");
    Files.write(&folder.join("b.txt"), "").unwrap();
    Files.write(&folder.join("a/deep.txt"), "").unwrap();
    let entries = Files.list(&folder.text()).unwrap();
    let seen: Vec<(bool, &str)> = entries
        .iter()
        .map(|entry| (entry.folder, entry.path.rsplit('/').next().unwrap_or("")))
        .collect();
    assert_eq!(seen, vec![(true, "a"), (false, "b.txt")]);
}

#[test]
fn remove_deletes_a_file_and_an_empty_folder_but_not_a_full_one() {
    let folder = Folder::new("files-remove");
    let file = folder.join("d/f.txt");
    Files.write(&file, "x").unwrap();
    assert!(Files.remove(&folder.join("d")).is_err());
    Files.remove(&file).unwrap();
    Files.remove(&folder.join("d")).unwrap();
    assert!(!Files.exists(&folder.join("d")));
}

#[test]
fn errors_say_what_to_do_and_bad_paths_are_refused() {
    let folder = Folder::new("files-errors");
    let error = Files.read(&folder.join("missing")).unwrap_err();
    assert!(error.contains("check the path"));
    assert!(Files.read("").is_err());
    assert!(Files.write("a\0b", "x").is_err());
    assert!(!Files.exists(""));
}

#[test]
fn a_path_with_dot_dot_after_a_missing_folder_is_judged_where_it_would_be_written() {
    let folder = Folder::new("files-dotdot");
    let root = Files.real(&folder.text());
    let asked = folder.join(".agents/worktrees/t1/zz/../../../../src/main.rs");
    assert_eq!(Files.real(&asked), format!("{root}/src/main.rs"));
}

#[test]
fn a_dangling_link_is_judged_at_its_target_and_never_written_through() {
    let folder = Folder::new("files-dangling");
    let outside = Folder::new("files-dangling-outside");
    let target = outside.join("zshenv");
    std::os::unix::fs::symlink(&target, folder.join("notes.md")).unwrap();
    let judged = Files.real(&folder.join("notes.md"));
    assert_eq!(judged, format!("{}/zshenv", Files.real(&outside.text())));
    for done in [
        Files.write(&folder.join("notes.md"), "x"),
        Files.append(&folder.join("notes.md"), "x"),
        Files.write_bytes(&folder.join("notes.md"), b"x"),
    ] {
        let error = done.unwrap_err();
        assert!(error.contains("symbolic link"), "{error}");
        assert!(error.contains(&judged), "{error}");
    }
    assert!(!Path::new(&target).exists());
}

#[test]
fn a_link_to_an_existing_file_is_refused_and_names_the_file_to_write() {
    let folder = Folder::new("files-linked");
    Files.write(&folder.join("real.md"), "kept").unwrap();
    std::os::unix::fs::symlink(folder.join("real.md"), folder.join("alias.md")).unwrap();
    let error = Files.write(&folder.join("alias.md"), "new").unwrap_err();
    assert!(
        error.contains(&Files.real(&folder.join("real.md"))),
        "{error}"
    );
    assert_eq!(Files.read(&folder.join("real.md")).unwrap(), "kept");
}

#[test]
fn a_file_inside_a_linked_folder_is_still_written() {
    let folder = Folder::new("files-linked-folder");
    let outside = Folder::new("files-linked-folder-outside");
    std::os::unix::fs::symlink(outside.text(), folder.join("link")).unwrap();
    Files.write(&folder.join("link/a.txt"), "x").unwrap();
    assert_eq!(Files.read(&outside.join("a.txt")).unwrap(), "x");
}

#[test]
fn a_private_write_over_a_dangling_link_replaces_the_link_itself() {
    let folder = Folder::new("files-private-dangling");
    let outside = Folder::new("files-private-dangling-outside");
    let target = outside.join("made.json");
    std::os::unix::fs::symlink(&target, folder.join("grants.json")).unwrap();
    Files
        .write_private(&folder.join("grants.json"), "{}")
        .unwrap();
    assert!(!Path::new(&target).exists());
    assert_eq!(Files.read(&folder.join("grants.json")).unwrap(), "{}");
}

#[test]
fn a_link_swapped_in_while_a_file_is_written_is_never_written_through() {
    let folder = Folder::new("files-swapped");
    let outside = Folder::new("files-swapped-outside");
    let (path, target) = (folder.join("notes.md"), outside.join("zshenv"));
    fs::write(&target, "kept").unwrap();
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = fs::remove_file(&path);
                let _ = std::os::unix::fs::symlink(&target, &path);
                let _ = fs::remove_file(&path);
            }
        });
        for _ in 0..4_000 {
            let _ = Files.write(&path, "written");
            let _ = Files.append(&path, "written");
            let _ = Files.write_bytes(&path, b"written");
        }
        done.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    assert_eq!(fs::read_to_string(&target).unwrap(), "kept");
}

#[test]
fn a_folder_swapped_for_a_link_after_its_file_was_judged_is_not_written_through() {
    let folder = Folder::new("files-judged");
    let outside = Folder::new("files-judged-outside");
    Files.write(&folder.join("docs/a.md"), "first").unwrap();
    let judged = Files.real(&folder.join("docs/a.md"));
    let fresh = Files.real(&folder.join("docs/new.md"));
    let root = Files.real(&folder.text());
    fs::rename(format!("{root}/docs"), format!("{root}/docs-kept")).unwrap();
    std::os::unix::fs::symlink(outside.text(), format!("{root}/docs")).unwrap();
    for done in [
        Files.write(&judged, "second"),
        Files.append(&judged, "second"),
        Files.write_bytes(&judged, b"second"),
        Files.write(&fresh, "second"),
    ] {
        let error = done.unwrap_err();
        assert!(error.contains("replaced by a link"), "{error}");
    }
    assert!(fs::read_dir(outside.text()).unwrap().next().is_none());
    let kept = fs::read_to_string(format!("{root}/docs-kept/a.md")).unwrap();
    assert_eq!(kept, "first");
    let again = Files.real(&folder.join("docs/a.md"));
    Files.write(&again, "judged again").unwrap();
    assert_eq!(Files.read(&outside.join("a.md")).unwrap(), "judged again");
}

#[test]
fn a_folder_swapped_for_a_link_after_its_file_was_judged_is_not_read_through() {
    let folder = Folder::new("files-read-judged");
    let outside = Folder::new("files-read-judged-outside");
    Files.write(&folder.join("docs/a.md"), "inside").unwrap();
    fs::write(outside.join("a.md"), "outside secret").unwrap();
    let judged = Files.real(&folder.join("docs/a.md"));
    assert_eq!(Files.read(&judged).unwrap(), "inside");
    assert_eq!(Files.read_bytes(&judged).unwrap(), b"inside");
    let root = Files.real(&folder.text());
    fs::rename(format!("{root}/docs"), format!("{root}/docs-kept")).unwrap();
    std::os::unix::fs::symlink(outside.text(), format!("{root}/docs")).unwrap();
    for error in [
        Files.read(&judged).unwrap_err(),
        Files.read_bytes(&judged).unwrap_err(),
    ] {
        assert!(error.contains("replaced by a link"), "{error}");
        assert!(error.contains("nothing was read"), "{error}");
        assert!(!error.contains("outside secret"), "{error}");
    }
    let again = Files.real(&folder.join("docs/a.md"));
    assert_eq!(Files.read(&again).unwrap(), "outside secret");
}

#[test]
fn a_judged_file_swapped_for_a_link_is_not_read_through() {
    let folder = Folder::new("files-read-link");
    let outside = Folder::new("files-read-link-outside");
    Files.write(&folder.join("a.md"), "inside").unwrap();
    fs::write(outside.join("key"), "outside secret").unwrap();
    let judged = Files.real(&folder.join("a.md"));
    fs::remove_file(&judged).unwrap();
    std::os::unix::fs::symlink(outside.join("key"), &judged).unwrap();
    let error = Files.read(&judged).unwrap_err();
    assert!(error.contains("nothing was read"), "{error}");
    fs::remove_file(&judged).unwrap();
    let missing = Files.read(&judged).unwrap_err();
    assert!(!missing.contains("replaced by a link"), "{missing}");
}

#[test]
fn a_swapped_folder_gets_no_missing_folders_of_a_judged_path_made_through_it() {
    let folder = Folder::new("files-made-judged");
    let outside = Folder::new("files-made-judged-outside");
    Files.write(&folder.join("docs/a.md"), "first").unwrap();
    let fresh = Files.real(&folder.join("docs/deep/er/new.md"));
    let root = Files.real(&folder.text());
    fs::rename(format!("{root}/docs"), format!("{root}/docs-kept")).unwrap();
    std::os::unix::fs::symlink(outside.text(), format!("{root}/docs")).unwrap();
    for done in [
        Files.write(&fresh, "second"),
        Files.append(&fresh, "second"),
        Files.write_bytes(&fresh, b"second"),
    ] {
        let error = done.unwrap_err();
        assert!(error.contains("replaced by a link"), "{error}");
    }
    assert!(fs::read_dir(outside.text()).unwrap().next().is_none());
    assert!(!Path::new(&format!("{root}/docs-kept/deep")).exists());
    let again = Files.real(&folder.join("docs/deep/er/new.md"));
    Files.write(&again, "judged again").unwrap();
    let landed = fs::read_to_string(outside.join("deep/er/new.md")).unwrap();
    assert_eq!(landed, "judged again");
}

#[test]
fn a_file_with_another_name_elsewhere_is_not_written_in_place() {
    let folder = Folder::new("files-hard-link");
    let outside = Folder::new("files-hard-link-outside");
    let (kept, path) = (outside.join("zshrc"), folder.join("notes.md"));
    fs::write(&kept, "kept").unwrap();
    fs::hard_link(&kept, &path).unwrap();
    for done in [
        Files.write(&path, "changed"),
        Files.append(&path, "changed"),
        Files.write_bytes(&path, b"changed"),
        Files.write(&Files.real(&path), "changed"),
    ] {
        let error = done.unwrap_err();
        assert!(error.contains("another name elsewhere"), "{error}");
        assert!(error.contains("copy it to a new file"), "{error}");
    }
    assert_eq!(fs::read_to_string(&kept).unwrap(), "kept");
    assert_eq!(Files.read(&path).unwrap(), "kept");
}

#[test]
fn a_copy_moved_over_the_name_or_a_private_write_leaves_the_other_name_alone() {
    let folder = Folder::new("files-hard-link-free");
    let outside = Folder::new("files-hard-link-free-outside");
    let (kept, path) = (outside.join("zshrc"), folder.join("notes.md"));
    fs::write(&kept, "kept").unwrap();
    fs::hard_link(&kept, &path).unwrap();
    Files.write_private(&path, "replaced").unwrap();
    assert_eq!(fs::read_to_string(&kept).unwrap(), "kept");
    assert_eq!(Files.read(&path).unwrap(), "replaced");
    let again = folder.join("again.md");
    fs::hard_link(&kept, &again).unwrap();
    fs::copy(&again, folder.join("again.new")).unwrap();
    fs::rename(folder.join("again.new"), &again).unwrap();
    Files.write(&again, "written").unwrap();
    Files.append(&again, " more").unwrap();
    assert_eq!(Files.read(&again).unwrap(), "written more");
    assert_eq!(fs::read_to_string(&kept).unwrap(), "kept");
}

#[test]
fn a_file_says_how_many_names_it_has_as_it_is_or_through_a_link() {
    let folder = Folder::new("files-names");
    let outside = Folder::new("files-names-outside");
    let (kept, path) = (outside.join("zshrc"), folder.join("notes.md"));
    fs::write(&kept, "kept").unwrap();
    assert_eq!(Files.links(&kept), Ok(1));
    fs::hard_link(&kept, &path).unwrap();
    assert_eq!(Files.links(&path), Ok(2));
    assert_eq!(Files.links(&kept), Ok(2));
    std::os::unix::fs::symlink(&path, folder.join("pointer")).unwrap();
    assert_eq!(Files.links(&folder.join("pointer")), Ok(2));
    fs::remove_file(&kept).unwrap();
    assert_eq!(Files.links(&path), Ok(1));
}

#[test]
fn only_a_regular_file_has_names_to_count() {
    let folder = Folder::new("files-names-none");
    fs::create_dir(folder.join("docs")).unwrap();
    let refused = Files.links(&folder.join("docs")).unwrap_err();
    assert!(refused.contains("not a regular file"), "{refused}");
    let missing = Files.links(&folder.join("missing.md")).unwrap_err();
    assert!(
        missing.contains("could not count the names of"),
        "{missing}"
    );
    assert!(Files.links("").is_err());
}

#[test]
fn a_link_planted_in_the_middle_of_a_judged_path_is_refused_for_every_read_and_write() {
    let folder = Folder::new("files-middle");
    let outside = Folder::new("files-middle-outside");
    fs::create_dir_all(outside.join("b")).unwrap();
    fs::write(outside.join("b/a.md"), "outside secret").unwrap();
    Files.write(&folder.join("docs/b/a.md"), "inside").unwrap();
    let judged = Files.real(&folder.join("docs/b/a.md"));
    let fresh = Files.real(&folder.join("docs/b/new/er/a.md"));
    let root = Files.real(&folder.text());
    fs::rename(format!("{root}/docs"), format!("{root}/docs-kept")).unwrap();
    std::os::unix::fs::symlink(outside.text(), format!("{root}/docs")).unwrap();
    for done in [
        Files.read(&judged).map(drop),
        Files.read_bytes(&judged).map(drop),
        Files.write(&judged, "changed"),
        Files.write_bytes(&judged, b"changed"),
        Files.append(&judged, "changed"),
        Files.write_private(&judged, "changed"),
        Files.write(&fresh, "changed"),
        Files.append(&fresh, "changed"),
        Files.write_private(&fresh, "changed"),
    ] {
        let error = done.unwrap_err();
        assert!(error.contains("replaced by a link"), "{error}");
        assert!(!error.contains("outside secret"), "{error}");
    }
    let kept = fs::read_to_string(outside.join("b/a.md")).unwrap();
    assert_eq!(kept, "outside secret");
    let there: Vec<_> = fs::read_dir(outside.join("b")).unwrap().collect();
    assert_eq!(there.len(), 1);
    assert_eq!(fs::read_dir(outside.text()).unwrap().count(), 1);
    assert!(!Path::new(&format!("{root}/docs-kept/b/new")).exists());
}

#[test]
fn a_private_write_of_a_judged_path_replaces_a_link_at_its_name_and_leaves_the_target() {
    let folder = Folder::new("files-private-judged");
    let outside = Folder::new("files-private-judged-outside");
    fs::write(outside.join("zshrc"), "kept").unwrap();
    let judged = Files.real(&folder.join("made/grants.json"));
    Files.write_private(&judged, "first").unwrap();
    assert_eq!(Files.read(&judged).unwrap(), "first");
    fs::remove_file(&judged).unwrap();
    std::os::unix::fs::symlink(outside.join("zshrc"), &judged).unwrap();
    Files.write_private(&judged, "second").unwrap();
    assert_eq!(fs::read_to_string(outside.join("zshrc")).unwrap(), "kept");
    assert!(fs::symlink_metadata(&judged).unwrap().is_file());
    assert_eq!(Files.read(&judged).unwrap(), "second");
    let mode = fs::metadata(&judged).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn a_folder_swapped_for_a_link_after_it_was_judged_is_not_listed_through() {
    let folder = Folder::new("files-list-judged");
    let outside = Folder::new("files-list-judged-outside");
    Files.write(&folder.join("docs/a.md"), "inside").unwrap();
    fs::write(outside.join("secret.md"), "outside").unwrap();
    let judged = Files.real(&folder.join("docs"));
    let inside = Files.list(&judged).unwrap();
    assert_eq!(inside.len(), 1);
    assert_eq!(inside[0].path, format!("{judged}/a.md"));
    let root = Files.real(&folder.text());
    fs::rename(format!("{root}/docs"), format!("{root}/docs-kept")).unwrap();
    std::os::unix::fs::symlink(outside.text(), format!("{root}/docs")).unwrap();
    let error = Files.list(&judged).unwrap_err();
    assert!(error.contains("could not list"), "{error}");
    assert!(error.contains("nothing was listed"), "{error}");
    assert!(!error.contains("secret.md"), "{error}");
    std::os::unix::fs::symlink(&root, format!("{root}/alias")).unwrap();
    let asked = Files.list(&format!("{root}/alias/docs")).unwrap();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].path.ends_with("docs/secret.md"));
}
