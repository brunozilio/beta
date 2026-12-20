use super::{Asked, Saying, asked};

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

fn said(text: &str) -> Saying {
    match asked(&words(text)) {
        Ok(Some(Asked::Say(saying))) => saying,
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn another_command_is_left_alone() {
    assert_eq!(asked(&words("mail list")), Ok(None));
    assert_eq!(asked(&[]), Ok(None));
}

#[test]
fn the_words_are_said_with_the_lead_voice() {
    let saying = said("voice say bom dia");
    assert_eq!(saying.text.as_deref(), Some("bom dia"));
    assert_eq!((saying.voice.as_str(), saying.to), ("pm_santa", None));
}

#[test]
fn a_voice_a_file_and_the_input_can_be_chosen() {
    let saying = said("voice say --voice pf_dora --to a.wav -");
    assert_eq!(saying.text, None);
    assert_eq!(saying.voice, "pf_dora");
    assert_eq!(saying.to.as_deref(), Some("a.wav"));
}

#[test]
fn what_is_missing_or_unknown_is_refused() {
    for wrong in [
        "voice sing",
        "voice say",
        "voice say --to",
        "voice say --loud oi",
        "voice download now",
    ] {
        assert!(
            asked(&words(wrong)).unwrap_err().contains("usage"),
            "{wrong}"
        );
    }
    let unknown = asked(&words("voice say --voice nobody oi")).unwrap_err();
    assert!(unknown.contains("pm_santa"));
}
