use json::Value;
use words::tr;

pub fn all() -> Value {
    let texts = [
        ("enter", tr!("Enter")),
        ("sso", tr!("Sign in with your company account")),
        ("name", tr!("Username")),
        ("password", tr!("Password")),
        ("wrong", tr!("Wrong username or password.")),
        ("sessions", tr!("Sessions")),
        ("new", tr!("New session")),
        ("folder", tr!("Folder on the server")),
        ("task", tr!("What should the agent do?")),
        ("start", tr!("Start")),
        ("cancel", tr!("Cancel")),
        ("leave", tr!("Sign out")),
        ("none", tr!("No session is open.")),
        ("pick", tr!("Choose a session or start a new one.")),
        ("message", tr!("Message the agent")),
        ("send", tr!("Send")),
        ("stop", tr!("Stop")),
        ("end", tr!("End session")),
        ("ended", tr!("Ended")),
        ("working", tr!("Working")),
        ("waiting", tr!("Waiting for you")),
        ("idle", tr!("Idle")),
        ("allow", tr!("Allow")),
        ("always", tr!("Allow for this session")),
        ("deny", tr!("Deny")),
        ("permission", tr!("Allow this tool call?")),
        ("answer", tr!("Answer")),
        ("other", tr!("Other answer")),
        ("review", tr!("Review the plan")),
        ("approve", tr!("Approve, ask before edits")),
        ("bypass", tr!("Approve and stop asking")),
        ("change", tr!("Ask for changes")),
        ("thinking", tr!("Thinking")),
        ("lost", tr!("Connection lost. Trying again…")),
        ("closed", tr!("This session has ended.")),
        ("watching", tr!("You can watch but not send messages.")),
        ("mode", tr!("Permission mode")),
        (
            "busy",
            tr!("Too many people are entering. Try again in a minute."),
        ),
        ("queued", tr!("Queued")),
        ("sure", tr!("End this session? The agent stops working.")),
    ];
    let each = |(name, text): (&str, &str)| (name.to_string(), Value::String(text.to_string()));
    Value::Object(texts.into_iter().map(each).collect())
}
