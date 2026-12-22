use super::parted;

#[test]
fn the_lines_for_the_memory_are_taken_out_of_the_answer_and_the_rest_stays() {
    let (shown, facts) = parted(
        "Done.\n\nremember: Staging runs in account 1234\n- Remember: Deploys go through ArgoCD\nremember:\nnot a remember: line\n",
    );
    assert_eq!(shown, "Done.\n\nnot a remember: line");
    let wanted = ["Staging runs in account 1234", "Deploys go through ArgoCD"];
    assert_eq!(facts, wanted);
    let plain = "Done.\n\n- one\n";
    assert_eq!(parted(plain), (plain.to_string(), Vec::new()));
}

#[test]
fn a_line_inside_a_code_block_is_code() {
    let code = "Set it:\n```yaml\nremember: true\n```\n";
    assert_eq!(parted(code), (code.to_string(), Vec::new()));
    let (shown, facts) = parted(&format!("{code}remember: it is on"));
    assert_eq!(shown, code.trim_end());
    assert_eq!(facts, ["it is on"]);
}
