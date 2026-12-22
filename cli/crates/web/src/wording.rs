use json::Value;
use words::drawn;

const TEXTS: [(&str, &str); 63] = [
    ("headline", drawn!("Your AI workspace.")),
    ("account", drawn!("Log in to your {} account")),
    ("name", drawn!("Username")),
    ("namehint", drawn!("Enter your username…")),
    ("password", drawn!("Password")),
    ("passwordhint", drawn!("Enter your password…")),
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
    (
        "ended",
        drawn!("Your sign-in ended. Sign in again to go back to where you were."),
    ),
    (
        "endedtyped",
        drawn!(
            "Your sign-in ended. Sign in again to go back to where you were; what you were typing is kept in this tab."
        ),
    ),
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
    ("passkeycancelled", drawn!("The passkey was not used.")),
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
        "passkeycompany",
        drawn!("Your company account keeps your passkeys."),
    ),
    ("passkeyadd", drawn!("Add a passkey")),
    ("passkeyremove", drawn!("Remove {}?")),
    ("passkeyname", drawn!("Name of the passkey")),
    ("passkeyadded", drawn!("Added on {}")),
    ("passkeyused", drawn!("Last used on {}")),
    ("passkeydone", drawn!("Passkey added.")),
    ("passkeygone", drawn!("Passkey removed.")),
    ("youraccount", drawn!("Your account")),
    ("remove", drawn!("Remove")),
    ("back", drawn!("Back")),
    ("connecttitle", drawn!("Connect this terminal?")),
    ("connect", drawn!("Connect")),
    ("cancel", drawn!("Cancel")),
    (
        "connectbad",
        drawn!("This link is not valid. Run /connect in the terminal again."),
    ),
    ("granttitle", drawn!("Connect {0} to {1}")),
    ("grantabout", drawn!("{0} will act as {1} on this server.")),
    ("grantplace", drawn!("You go back to {} when you approve.")),
    ("grantwhat", drawn!("What {0} can access")),
    (
        "grantbad",
        drawn!("This connection is not valid. Start again from the app you are connecting."),
    ),
    ("approve", drawn!("Approve")),
    ("squad", drawn!("Squad")),
    ("allsquads", drawn!("All squads")),
    ("scopeterminal", drawn!("Use this server from the terminal")),
    (
        "scopeterminalabout",
        drawn!("Everything you can do on this server, for 90 days"),
    ),
    ("scopesee", drawn!("View tasks")),
    (
        "scopeseeabout",
        drawn!("Read the board, conversations and changes"),
    ),
    ("scopework", drawn!("Work on tasks")),
    ("scopeworkabout", drawn!("Create, move and message tasks")),
    ("scopeapprove", drawn!("Approve and deliver")),
    (
        "scopeapproveabout",
        drawn!("Accept plans, allow commands, open and merge pull requests"),
    ),
    ("scopeaccounts", drawn!("Accounts")),
    (
        "scopeaccountsabout",
        drawn!("See and connect AI providers, GitHub and services"),
    ),
    ("scopebrowser", drawn!("Browser")),
    (
        "scopebrowserabout",
        drawn!("Use your Chrome, where you are signed in"),
    ),
    ("scopemanage", drawn!("Manage the server")),
    (
        "scopemanageabout",
        drawn!("Change squads, people, permissions and the console"),
    ),
];

pub fn all(language: &str) -> Value {
    let each = |(name, text): (&str, &str)| {
        let said = words::tr_in(language, text).to_string();
        (name.to_string(), Value::String(said))
    };
    Value::Object(TEXTS.into_iter().map(each).collect())
}
