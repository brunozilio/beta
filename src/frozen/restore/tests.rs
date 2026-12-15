use super::{LONGEST, of};
use sdk::hook::Work;

fn tree() -> String {
    toolbox::brand::fill("/work/app/{folder}/worktrees/ABC-1")
}

fn paths(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|name| format!("{}{name}", tree()))
        .collect()
}

#[test]
fn each_changed_file_is_restored_alone_from_its_worktree_quoted_and_literal() {
    let fresh = paths(&["/src/test/OrderIT.java", "/e2e/it's [new].cy.ts"]);
    let restore = of(&fresh, true).unwrap();
    let tree = tree();
    assert_eq!(
        restore.command,
        format!(
            "git -C '{tree}' --literal-pathspecs checkout -- 'src/test/OrderIT.java'; git -C '{tree}' --literal-pathspecs checkout -- 'e2e/it'\\''s [new].cy.ts'"
        )
    );
    assert_eq!(restore.paths, fresh);
}

#[test]
fn the_list_and_a_file_outside_a_worktree_are_left_to_be_reported() {
    let list = format!("{}.frozen", tree());
    let outside = "/work/app/src/test/OrderIT.java".to_string();
    assert_eq!(of(&[list.clone(), outside.clone()], true), None);
    let mut fresh = paths(&["/a.ts"]);
    fresh.extend([list, outside]);
    assert_eq!(of(&fresh, true).unwrap().paths, paths(&["/a.ts"]));
    assert_eq!(of(&[], true), None);
}

#[test]
fn a_subagents_restore_enters_the_worktree_so_the_command_is_judged_there() {
    let fresh = paths(&["/a.ts"]);
    let tree = tree();
    let restore = of(&fresh, false).unwrap();
    assert_eq!(
        restore.command,
        format!("cd '{tree}' && git -C '{tree}' --literal-pathspecs checkout -- 'a.ts'")
    );
    let odd = vec![toolbox::brand::fill(
        "/work/a (b)/{folder}/worktrees/ABC-1/a.ts",
    )];
    assert!(of(&odd, false).unwrap().command.starts_with("git -C "));
}

#[test]
fn a_restore_too_long_for_one_command_leaves_the_rest_to_be_reported() {
    let name = "x".repeat(200);
    let fresh: Vec<String> = (0..200)
        .map(|at| format!("{}/{name}{at}.ts", tree()))
        .collect();
    let restore = of(&fresh, true).unwrap();
    assert!(restore.command.len() <= LONGEST);
    assert!(!restore.paths.is_empty() && restore.paths.len() < fresh.len());
    assert_eq!(restore.paths[..], fresh[..restore.paths.len()]);
    let last = restore.paths.last().unwrap().rsplit('/').next().unwrap();
    assert!(restore.command.ends_with(&format!("'{last}'")));
}

#[test]
fn the_restore_is_one_bash_call() {
    let restore = of(&paths(&["/a.ts"]), true).unwrap();
    let Work::Tool { tool, args } = restore.work() else {
        panic!("not a tool call");
    };
    assert_eq!(tool, "Bash");
    let command = args.get("command").and_then(json::Value::as_str);
    assert_eq!(command, Some(restore.command.as_str()));
}
