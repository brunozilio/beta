use json::Value;
use words::tr;

pub fn all() -> Value {
    let texts = [
        ("enter", tr!("Enter")),
        ("sso", tr!("Sign in with your company account")),
        ("name", tr!("Username")),
        ("password", tr!("Password")),
        ("wrong", tr!("Wrong username or password.")),
        (
            "busy",
            tr!("Too many people are entering. Try again in a minute."),
        ),
        ("lost", tr!("Connection lost. Trying again…")),
        ("leave", tr!("Sign out")),
        ("opening", tr!("Opening the board…")),
        (
            "missing",
            tr!("The board did not open. Whoever runs this server can install it again."),
        ),
    ];
    let each = |(name, text): (&str, &str)| (name.to_string(), Value::String(text.to_string()));
    Value::Object(texts.into_iter().map(each).collect())
}
