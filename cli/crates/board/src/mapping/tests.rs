use super::captured::Shelf;
use super::checked::read;
use super::{TOOL, early, heard, pictures, recorded, shown};
use crate::card::Card;
use crate::events::Folded;
use crate::testing::{Scratch, parsed};
use crate::value::{list, string, text, whole};
use json::Value;
use std::fs;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

fn file(path: &str, line: &str) -> String {
    format!(
        "diff --git a/{path} b/{path}\nindex 1..2 100644\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-old\n+{line}\n"
    )
}

fn diff(files: &[(&str, &str)]) -> String {
    files.iter().map(|(path, line)| file(path, line)).collect()
}

fn map(clusters: &str) -> Value {
    parsed(&format!(r#"{{"clusters":[{clusters}]}}"#))
}

fn refused(clusters: &str) -> String {
    read(&map(clusters)).unwrap_err()
}

fn kept(given: &Value, changes: &str, shelf: &Shelf) -> (Card, Vec<String>) {
    let (value, notes) = recorded(read(given).unwrap(), (changes, &folders()), shelf).unwrap();
    let mut card = Card::blank("map-1", vec![]);
    card.set("review", value);
    (card, notes)
}

fn folders() -> Vec<String> {
    ["api", "web", ""].map(str::to_string).to_vec()
}

fn names(cluster: &Value, key: &str) -> Vec<String> {
    let each = list(cluster, key).iter().filter_map(Value::as_str);
    each.map(str::to_string).collect()
}

fn shelf<'a>(root: &'a Scratch, data: &'a Scratch) -> Shelf<'a> {
    Shelf {
        root: &root.0,
        data: &data.0,
        id: "map-1",
        random: &testkit::Fixed,
    }
}

#[test]
fn a_map_is_short_text_with_each_file_in_one_cluster() {
    let fine =
        r#"{"name":"Card vault","changes":["Stores <b>cards</b>"],"files":["api/vault.ts"]}"#;
    let read_back = read(&map(fine)).unwrap();
    assert_eq!(read_back.clusters[0].changes, ["Stores <b>cards</b>"]);
    let one = r#"{"name":"A","changes":["x"],"files":["a.ts"]}"#;
    assert!(refused(&[one; 13].join(",")).contains("1 to 12"));
    let long = format!(
        r#"{{"name":"{}","changes":["x"],"files":["a.ts"]}}"#,
        "n".repeat(61)
    );
    assert!(refused(&long).contains("60 characters"));
    let lines = r#"{"name":"A","changes":["a","b","c","d"],"files":["a.ts"]}"#;
    assert!(refused(lines).contains("changes"));
    let broken = r#"{"name":"A","changes":["one\ntwo"],"files":["a.ts"]}"#;
    assert!(refused(broken).contains("one line"));
    let twice = format!("{one},{}", one.replace("\"A\"", "\"B\""));
    assert!(refused(&twice).contains("a.ts is in two clusters"));
    for wrong in ["../etc/passwd", "/etc/passwd", "a/./b", ""] {
        let given = format!(r#"{{"name":"A","changes":["x"],"files":["{wrong}"]}}"#);
        assert!(refused(&given).contains("not a path"), "{wrong}");
    }
    let empty = r#"{"name":"A","changes":["x"],"files":["a.ts"],"captures":[{"caption":"c"}]}"#;
    assert!(refused(empty).contains("before or an after"));
    let start = parsed(&format!(r#"{{"start":"Z","clusters":[{one}]}}"#));
    assert!(read(&start).unwrap_err().contains("no cluster"));
}

#[test]
fn only_the_task_s_changed_files_are_kept_and_the_rest_fall_into_a_last_cluster() {
    let (root, data) = (Scratch::new("map"), Scratch::new("map"));
    let given = parsed(
        r#"{"start":"Vault","clusters":[
        {"name":"Gone","changes":["x"],"files":["old.ts"]},
        {"name":"Vault","changes":["Stores cards"],"files":["api/vault.ts","nowhere.ts"],
         "flows":[{"name":"Checkout","steps":["Open the cart","Pay"]}]}]}"#,
    );
    let changes = diff(&[("api/vault.ts", "a"), ("web/list.tsx", "b")]);
    let (card, notes) = kept(&given, &changes, &shelf(&root, &data));
    assert_eq!(notes.len(), 2);
    assert!(notes[1].contains("nowhere.ts"));
    let map = shown(&card, &changes);
    let clusters = list(&map, "clusters");
    assert_eq!(clusters.len(), 2);
    assert_eq!(whole(&map, "start"), Some(0));
    assert_eq!(names(&clusters[0], "files"), ["api/vault.ts"]);
    assert_eq!(text(&list(&clusters[0], "flows")[0], "name"), "Checkout");
    assert_eq!(clusters[1].get("other"), Some(&Value::Bool(true)));
    assert_eq!(names(&clusters[1], "files"), ["web/list.tsx"]);
    assert_eq!(shown(&Card::blank("none", vec![]), &changes), Value::Null);
    let nothing = map_of(r#"{"name":"A","changes":["x"],"files":["z.ts"]}"#);
    assert!(recorded(nothing, (&changes, &folders()), &shelf(&root, &data)).is_err());
}

fn map_of(cluster: &str) -> super::checked::Map {
    read(&map(cluster)).unwrap()
}

#[test]
fn a_file_whose_diff_changed_since_the_map_was_recorded_is_stale() {
    let (root, data) = (Scratch::new("map"), Scratch::new("map"));
    let given = map(r#"{"name":"A","changes":["x"],"files":["a.ts","b.ts"]}"#);
    let before = diff(&[("a.ts", "one"), ("b.ts", "two")]);
    let (card, _) = kept(&given, &before, &shelf(&root, &data));
    let same = shown(&card, &before);
    assert!(names(&list(&same, "clusters")[0], "stale").is_empty());
    let after = diff(&[("a.ts", "one"), ("b.ts", "three")]);
    let changed = shown(&card, &after);
    assert_eq!(names(&list(&changed, "clusters")[0], "stale"), ["b.ts"]);
    let fewer = shown(&card, &diff(&[("b.ts", "two")]));
    assert_eq!(names(&list(&fewer, "clusters")[0], "files"), ["b.ts"]);
}

#[test]
fn a_capture_is_kept_only_when_it_is_a_picture_inside_the_task_s_folder() {
    let (root, data, away) = (
        Scratch::new("map"),
        Scratch::new("map"),
        Scratch::new("map"),
    );
    fs::create_dir_all(root.0.join(".agents/browser")).unwrap();
    fs::write(root.0.join(".agents/browser/after.png"), PNG).unwrap();
    fs::write(root.0.join("page.html"), "<svg onload=x>").unwrap();
    fs::write(away.0.join("secret.png"), PNG).unwrap();
    std::os::unix::fs::symlink(away.0.join("secret.png"), root.0.join("link.png")).unwrap();
    let given = map(r#"{"name":"A","changes":["x"],"files":["a.ts"],"captures":[
        {"before":"page.html","after":".agents/browser/after.png","caption":"The toggle"},
        {"after":"link.png"},{"before":"missing.png"}]}"#);
    let (card, notes) = kept(&given, &diff(&[("a.ts", "one")]), &shelf(&root, &data));
    assert_eq!(notes.len(), 3, "{notes:?}");
    let captures = list(
        &list(card.0.get("review").unwrap(), "clusters")[0],
        "captures",
    )
    .to_vec();
    assert_eq!(captures.len(), 1);
    assert_eq!(captures[0].get("before"), Some(&Value::Null));
    assert_eq!(text(&captures[0], "caption"), "The toggle");
    let name = text(&captures[0], "after").to_string();
    assert_eq!(
        fs::read(data.0.join("images/map-1").join(&name)).unwrap(),
        PNG
    );
    assert_eq!(pictures(&card), [name]);
}

#[test]
fn only_a_review_map_the_tool_accepted_is_taken_from_the_timeline() {
    let input = map(r#"{"name":"A","changes":["x"],"files":["a.ts"]}"#);
    let tool = |status: &str| {
        let fields = vec![
            ("kind", string("tool")),
            ("name", string(TOOL)),
            ("status", string(status)),
            ("input", input.clone()),
        ];
        crate::value::object(fields)
    };
    let ended = |ok: bool| {
        parsed(&format!(
            r#"{{"type":"tool_result","name":"{TOOL}","ok":{ok}}}"#
        ))
    };
    let mut folded = Folded::default();
    heard(&[tool("failed")], &ended(false), &mut folded);
    assert_eq!(folded.review, None);
    heard(&[tool("done")], &ended(true), &mut folded);
    assert_eq!(folded.review, Some(input));
}

#[test]
fn a_cluster_keeps_the_steps_of_its_flows_it_touches_and_a_map_without_them_still_reads() {
    let (root, data) = (Scratch::new("map"), Scratch::new("map"));
    let checkout = r#"{"name":"Checkout","steps":["Open the cart","Pay"]}"#;
    let with = |touches: &str| {
        format!(
            r#"{{"name":"Vault","changes":["x"],"files":["api/vault.ts"],"flows":[{checkout}],"touches":[{touches}]}}"#
        )
    };
    let changes = diff(&[("api/vault.ts", "a")]);
    let given = map(&with(r#"{"flow":"Checkout","step":2}"#));
    let (card, _) = kept(&given, &changes, &shelf(&root, &data));
    let map = shown(&card, &changes);
    let touched = list(&list(&map, "clusters")[0], "touches");
    assert_eq!(text(&touched[0], "flow"), "Checkout");
    assert_eq!(whole(&touched[0], "step"), Some(2));
    assert!(refused(&with(r#"{"flow":"Refund","step":1}"#)).contains("none of its flows"));
    assert!(refused(&with(r#"{"flow":"Checkout","step":3}"#)).contains("from 1 to 2"));
    assert!(refused(&with(r#"{"flow":"Checkout","step":0.5}"#)).contains("from 1 to 2"));
    let twice = with(r#"{"flow":"Checkout","step":1}"#)
        .replace(checkout, &format!("{checkout},{checkout}"));
    assert!(refused(&twice).contains("two flows are named Checkout"));
    let mut before = Card::blank("map-2", vec![]);
    before.set(
        "review",
        parsed(&format!(
            r#"{{"at":1,"start":"Vault","clusters":[{{"name":"Vault","changes":["x"],"files":["api/vault.ts"],"flows":[{checkout}]}}]}}"#
        )),
    );
    let old = shown(&before, &changes);
    assert!(list(&list(&old, "clusters")[0], "touches").is_empty());
    assert_eq!(
        text(&list(&list(&old, "clusters")[0], "flows")[0], "name"),
        "Checkout"
    );
}

#[test]
fn a_path_that_misses_only_its_repository_s_folder_is_completed_when_one_change_fits() {
    let (root, data) = (Scratch::new("map"), Scratch::new("map"));
    let given = map(
        r#"{"name":"A","changes":["x"],"files":["src/a.ts","README.md"]},
        {"name":"B","changes":["x"],"files":["web/b.ts","b.ts","other/a.ts"]}"#,
    );
    let files = ["api/src/a.ts", "api/README.md", "web/README.md", "web/b.ts"];
    let changes = diff(&files.map(|file| (file, "new")));
    let (card, notes) = kept(&given, &changes, &shelf(&root, &data));
    let map = shown(&card, &changes);
    let clusters = list(&map, "clusters");
    assert_eq!(names(&clusters[0], "files"), ["api/src/a.ts"]);
    assert_eq!(names(&clusters[1], "files"), ["web/b.ts"]);
    let rest = ["api/README.md", "web/README.md"];
    assert_eq!(names(&clusters[2], "files"), rest);
    assert_eq!(notes.len(), 2, "{notes:?}");
}

#[test]
fn a_map_whose_files_all_miss_the_only_repository_s_folder_is_kept() {
    let (root, data) = (Scratch::new("map"), Scratch::new("map"));
    let given = map(
        r#"{"name":"A","changes":["x"],"files":["cli/page/app.js","cli/page/rail.js"]},
        {"name":"B","changes":["x"],"files":["cli/CLAUDE.md"]}"#,
    );
    let files = ["cli/page/app.js", "cli/page/rail.js", "cli/CLAUDE.md"];
    let changes = files.map(|path| (format!("beta/{path}"), "new"));
    let changes: String = changes
        .iter()
        .map(|(path, line)| file(path, line))
        .collect();
    let folders = ["beta".to_string()];
    let shelf = shelf(&root, &data);
    let (value, notes) = recorded(read(&given).unwrap(), (&changes, &folders), &shelf).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(list(&value, "clusters").len(), 2);
}

fn whys(shown: &Value) -> Vec<Option<&str>> {
    let each = list(shown, "clusters").iter();
    each.map(|one| one.get("uncaptured").and_then(Value::as_str))
        .collect()
}

#[test]
fn a_screen_left_without_a_capture_is_shown_with_the_reason_given_for_it() {
    let (root, data) = (Scratch::new("map"), Scratch::new("map"));
    let changes = diff(&[
        ("web/a.tsx", "one"),
        ("b.ts", "two"),
        ("page.js", "three"),
        ("web/c.css", "four"),
    ]);
    let given = map(
        r#"{"name":"A","changes":["x"],"files":["web/a.tsx"],"uncaptured":"No browser here"},
        {"name":"B","changes":["y"],"files":["b.ts"]},
        {"name":"C","changes":["z"],"files":["page.js"],"uncaptured":"Needs a phone"}"#,
    );
    let (card, _) = kept(&given, &changes, &shelf(&root, &data));
    let found = shown(&card, &changes);
    let expected = [
        Some("No browser here"),
        None,
        Some("Needs a phone"),
        Some(""),
    ];
    assert_eq!(whys(&found), expected);
}

#[test]
fn a_recording_is_kept_as_a_capture_and_a_refused_one_leaves_its_screen_without() {
    let (root, data) = (Scratch::new("map"), Scratch::new("map"));
    fs::write(root.0.join("flow.mp4"), b"\0\0\0\x18ftypisomrest").unwrap();
    fs::write(root.0.join("false.mp4"), b"<script>").unwrap();
    let changes = diff(&[("web/a.tsx", "one"), ("web/b.tsx", "two")]);
    let given = map(
        r#"{"name":"A","changes":["x"],"files":["web/a.tsx"],"captures":[{"after":"flow.mp4"}]},
        {"name":"B","changes":["y"],"files":["web/b.tsx"],"captures":[{"after":"false.mp4"}]}"#,
    );
    let (card, notes) = kept(&given, &changes, &shelf(&root, &data));
    assert!(pictures(&card)[0].ends_with(".mp4"));
    assert_eq!((pictures(&card).len(), notes.len()), (1, 1));
    assert_eq!(whys(&shown(&card, &changes)), [None, Some("")]);
}

#[test]
fn the_groups_are_told_before_the_changes_until_the_task_is_merged() {
    let (root, data) = (Scratch::new("early"), Scratch::new("early-data"));
    let given = map(r#"{"name":"One","changes":["x"],"files":["b.ts"]}"#);
    let changes = diff(&[("b.ts", "one")]);
    let (mut card, _) = kept(&given, &changes, &shelf(&root, &data));
    assert_eq!(early(&card), shown(&card, &changes));
    card.set("pull", parsed(r#"{"state":"MERGED"}"#));
    assert_eq!(early(&card), Value::Null);
    assert_eq!(early(&Card::blank("none", vec![])), Value::Null);
}
