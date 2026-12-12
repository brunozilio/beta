use super::{Setting, Settings};

const SCHEMA: [Setting; 2] = [
    Setting {
        key: "api",
        default: "https://api.example.com",
    },
    Setting {
        key: "models",
        default: "a b  c",
    },
];

#[test]
fn defaults_apply_and_overrides_win() {
    let settings = Settings::from_defaults(&SCHEMA).with("api", "http://local");
    assert_eq!(settings.get("api"), "http://local");
    assert_eq!(settings.get("missing"), "");
}

#[test]
fn words_split_on_any_whitespace() {
    let settings = Settings::from_defaults(&SCHEMA);
    assert_eq!(settings.words("models"), vec!["a", "b", "c"]);
}
