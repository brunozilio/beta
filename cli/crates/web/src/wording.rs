use json::Value;
use words::drawn;

const TEXTS: [(&str, &str); 45] = [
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
    (
        "passkeyplace",
        drawn!("Passkeys work at the https address of this server, or at localhost."),
    ),
    (
        "passkeybrowser",
        drawn!("This browser does not support passkeys."),
    ),
    (
        "passkeycancelled",
        drawn!("The passkey was not used. Try again when you are ready."),
    ),
    (
        "passkeyunknown",
        drawn!(
            "This passkey does not open this server. Sign in with your password and add it again."
        ),
    ),
    (
        "passkeyfailed",
        drawn!("The passkey did not work. Try again."),
    ),
    (
        "passkeytaken",
        drawn!("This device already has a passkey for your account."),
    ),
    ("passkeypassword", drawn!("That is not your password.")),
    (
        "passkeyabout",
        drawn!(
            "Sign in with your fingerprint, your face or the code of your device, without a password."
        ),
    ),
    (
        "passkeycompany",
        drawn!("You sign in with your company account, so it keeps your passkeys."),
    ),
    ("passkeyadd", drawn!("Add a passkey")),
    ("passkeyremove", drawn!("Remove a passkey")),
    ("passkeyname", drawn!("Name of the passkey")),
    (
        "passkeyconfirm",
        drawn!("Your password confirms that it is you."),
    ),
    ("passkeyadded", drawn!("Added on {}")),
    ("passkeyused", drawn!("Last used on {}")),
    (
        "passkeydone",
        drawn!("Passkey added. Use it the next time you sign in."),
    ),
    (
        "passkeygone",
        drawn!("Passkey removed. What it had opened is closed."),
    ),
    (
        "passkeygoing",
        drawn!("{} will no longer open this server."),
    ),
    ("youraccount", drawn!("Your account")),
    ("remove", drawn!("Remove")),
    ("back", drawn!("Back")),
    ("connecttitle", drawn!("Connect this terminal?")),
    (
        "connectabout",
        drawn!(
            "It will open and drive sessions on this server as you. Allow it only if you asked for this in your terminal."
        ),
    ),
    ("connect", drawn!("Connect")),
    ("cancel", drawn!("Cancel")),
    (
        "connectbad",
        drawn!("This link is not valid. Run /connect in the terminal again."),
    ),
];

pub fn all(language: &str) -> Value {
    let each = |(name, text): (&str, &str)| {
        let said = words::tr_in(language, text).to_string();
        (name.to_string(), Value::String(said))
    };
    Value::Object(TEXTS.into_iter().map(each).collect())
}
