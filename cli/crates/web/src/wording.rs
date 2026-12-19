use json::Value;
use words::drawn;

const TEXTS: [(&str, &str); 20] = [
    ("headline", drawn!("Your AI workspace.")),
    ("account", drawn!("Log in to your {} account")),
    ("name", drawn!("Username")),
    ("namehint", drawn!("Enter your username…")),
    ("other", drawn!("Use another account")),
    ("password", drawn!("Password")),
    ("passwordhint", drawn!("Enter your password…")),
    (
        "forgot",
        drawn!("Forgot it? Whoever runs this server can set a new one."),
    ),
    ("enter", drawn!("Continue")),
    ("or", drawn!("or continue with")),
    ("sso", drawn!("Sign in with your company account")),
    ("nosso", drawn!("SSO is not set up on this server yet.")),
    ("nopasskey", drawn!("Passkeys are not available yet.")),
    ("language", drawn!("Language")),
    ("wrong", drawn!("Wrong username or password.")),
    (
        "busy",
        drawn!("Too many people are entering. Try again in a minute."),
    ),
    ("lost", drawn!("Connection lost. Trying again…")),
    ("leave", drawn!("Sign out")),
    ("opening", drawn!("Opening the board…")),
    (
        "missing",
        drawn!("The board did not open. Whoever runs this server can install it again."),
    ),
];

pub fn all(language: &str) -> Value {
    let each = |(name, text): (&str, &str)| {
        let said = words::tr_in(language, text).to_string();
        (name.to_string(), Value::String(said))
    };
    Value::Object(TEXTS.into_iter().map(each).collect())
}
