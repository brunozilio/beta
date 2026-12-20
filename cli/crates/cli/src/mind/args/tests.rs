use super::{Asked, asked};

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

#[test]
fn the_model_verbs_are_read() {
    assert_eq!(asked(&words("model")), Ok(Some(Asked::Help)));
    assert_eq!(asked(&words("model download")), Ok(Some(Asked::Download)));
    assert_eq!(asked(&words("model serve")), Ok(Some(Asked::Serve(None))));
    let elsewhere = Some(Asked::Serve(Some("0.0.0.0:9000".to_string())));
    assert_eq!(
        asked(&words("model serve --address 0.0.0.0:9000")),
        Ok(elsewhere)
    );
}

#[test]
fn another_command_is_left_alone_and_a_wrong_verb_is_refused() {
    assert_eq!(asked(&words("voice say oi")), Ok(None));
    assert!(asked(&words("model run")).is_err());
}
