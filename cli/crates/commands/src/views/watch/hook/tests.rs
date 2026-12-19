use super::*;

#[test]
fn the_header_and_secret_are_asked_only_for_a_signed_webhook() {
    let steps = steps();
    let headers: Vec<&str> = steps.iter().map(|step| step.header.as_str()).collect();
    assert_eq!(headers, ["Name", "Prompt", "Signature", "Header", "Secret"]);
    let signed = Some((2, steps[2].choices[1].clone()));
    assert_eq!(
        (steps[3].needs.clone(), steps[4].needs.clone()),
        (signed.clone(), signed)
    );
    assert!(steps[4].secret && !steps[3].secret);
    assert_eq!(steps[3].fills[0].1, HEADER);
}
