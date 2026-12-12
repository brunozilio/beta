use super::chosen;

fn words(list: &[&str]) -> Option<Vec<String>> {
    Some(list.iter().map(|each| each.to_string()).collect())
}

fn pick(vars: &[(&str, &str)], installed: &[&str], macos: bool) -> Option<Vec<String>> {
    let var = |name: &str| {
        let found = vars.iter().find(|(key, _)| *key == name);
        found.map(|(_, value)| value.to_string())
    };
    let found = |program: &str| installed.contains(&program);
    chosen(&var, &found, macos)
}

#[test]
fn the_visual_editor_wins_then_the_editor_and_a_window_editor_never_waits() {
    let both = [("VISUAL", "code -w"), ("EDITOR", "zed")];
    assert_eq!(pick(&both, &[], true), words(&["code"]));
    let editor = [("VISUAL", " "), ("EDITOR", "subl --wait -n")];
    assert_eq!(pick(&editor, &[], true), words(&["subl", "-n"]));
}

#[test]
fn a_terminal_editor_is_never_used_even_when_it_is_set() {
    let vim = [("VISUAL", "/usr/bin/vim"), ("EDITOR", "nano")];
    assert_eq!(pick(&vim, &["code"], true), words(&["code"]));
    assert_eq!(pick(&vim, &[], true), words(&["open", "-t"]));
    assert_eq!(pick(&[("EDITOR", "vi")], &[], false), None);
}

#[test]
fn inside_a_code_editor_the_file_opens_there() {
    let vscode = [("TERM_PROGRAM", "vscode")];
    assert_eq!(pick(&vscode, &["code", "cursor"], true), words(&["code"]));
    let cursor = [("TERM_PROGRAM", "vscode"), ("CURSOR_TRACE_ID", "x")];
    assert_eq!(pick(&cursor, &["code", "cursor"], true), words(&["cursor"]));
}

#[test]
fn without_a_choice_an_installed_code_editor_then_the_system_text_editor() {
    assert_eq!(pick(&[], &["cursor"], true), words(&["cursor"]));
    assert_eq!(pick(&[], &[], true), words(&["open", "-t"]));
    assert_eq!(pick(&[], &["xdg-open"], false), words(&["xdg-open"]));
    assert_eq!(pick(&[], &[], false), None);
}
