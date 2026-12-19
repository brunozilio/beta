use super::{asked, written};

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_string()).collect()
}

#[test]
fn sign_in_takes_one_provider_and_anything_else_is_refused_with_the_help() {
    assert_eq!(
        asked(&args(&["sign-in", "openai"])),
        Ok(Some("openai".to_string()))
    );
    assert_eq!(asked(&args(&["-p", "hi"])), Ok(None));
    for wrong in [
        &["sign-in"][..],
        &["sign-in", "--help"],
        &["sign-in", "a", "b"],
    ] {
        let refused = asked(&args(wrong)).unwrap_err();
        assert!(refused.contains("sign-in <provider>"), "{refused}");
    }
}

#[test]
fn the_sign_in_goes_to_the_output_alone_and_the_variable_is_named_apart() {
    let (mut out, mut told) = (Vec::new(), Vec::new());
    written("openai", r#"{"api_key":""}"#, &mut out, &mut told);
    assert_eq!(String::from_utf8_lossy(&out), "{\"api_key\":\"\"}\n");
    let told = String::from_utf8_lossy(&told).to_string();
    assert!(
        told.contains(&sys::brand::variable("SIGN_IN_OPENAI")),
        "{told}"
    );
}
