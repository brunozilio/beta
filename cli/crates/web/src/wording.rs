use json::Value;
use words::drawn;

const TEXTS: [(&str, &str); 42] = [
    ("headline", drawn!("Your AI workspace.")),
    ("account", drawn!("Log in to your {} account")),
    ("name", drawn!("Username")),
    ("namehint", drawn!("Enter your username…")),
    ("password", drawn!("Password")),
    ("passwordhint", drawn!("Enter your password…")),
    ("enter", drawn!("Continue")),
    ("or", drawn!("or continue with")),
    ("sso", drawn!("Sign in with your company account")),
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
    ("back", drawn!("Back")),
    ("cancel", drawn!("Cancel")),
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
    ("scopeworker", drawn!("Run the tasks' commands")),
    (
        "scopeworkerabout",
        drawn!("Receive the code of the tasks and run their commands in containers"),
    ),
];

pub fn all(language: &str) -> Value {
    let each = |(name, text): (&str, &str)| {
        let said = words::tr_in(language, text).to_string();
        (name.to_string(), Value::String(said))
    };
    Value::Object(TEXTS.into_iter().map(each).collect())
}
