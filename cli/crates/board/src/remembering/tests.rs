use super::{Passed, parted};

fn told(words: &str) -> (String, Vec<String>) {
    let Passed { shown, facts, .. } = parted(words);
    (shown, facts)
}

#[test]
fn the_lines_for_the_memory_are_taken_out_of_the_answer_and_the_rest_stays() {
    let (shown, facts) = told(
        "Done.\n\nremember: Staging runs in account 1234\n- Remember: Deploys go through ArgoCD\nremember:\nnot a remember: line\n",
    );
    assert_eq!(shown, "Done.\n\nnot a remember: line");
    let wanted = ["Staging runs in account 1234", "Deploys go through ArgoCD"];
    assert_eq!(facts, wanted);
    let plain = "Done.\n\n- one\n";
    assert_eq!(told(plain), (plain.to_string(), Vec::new()));
}

#[test]
fn a_line_inside_a_code_block_is_code() {
    let code = "Set it:\n```yaml\nremember: true\n```\n";
    assert_eq!(told(code), (code.to_string(), Vec::new()));
    let (shown, facts) = told(&format!("{code}remember: it is on"));
    assert_eq!(shown, code.trim_end());
    assert_eq!(facts, ["it is on"]);
}

#[test]
fn the_answer_to_each_review_note_is_taken_out_with_the_note_it_names() {
    let said = parted(
        "All done.\n\nnote-mx1-2g: fixed: Read inside the lock\n- `note-mx1-2h: kept: The caller checks it`\nnote-worthy: this stays\nNote that it runs",
    );
    assert_eq!(
        said.shown,
        "All done.\n\nnote-worthy: this stays\nNote that it runs"
    );
    let wanted = [
        ("mx1-2g", "fixed: Read inside the lock"),
        ("mx1-2h", "kept: The caller checks it"),
    ];
    let wanted = wanted.map(|(id, words)| (id.to_string(), words.to_string()));
    assert_eq!(said.replies, wanted);
    assert!(said.facts.is_empty());
}
