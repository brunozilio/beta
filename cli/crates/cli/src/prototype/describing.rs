use json::schema::{Schema, optional, required};
use toolbox::drawing::OPTIONS;
use toolbox::prototype::DECISIONS;

pub const ABOUT: &str = "Show the person the options of a screen in the project's own front end, running with mocked data, while you plan a task that changes what they see. First `prepare`: it copies the project to a folder only for this and says how the address picks the options. Write all the options in that copy, then `show`: it installs, serves, takes a picture of every mix of options, shows them side by side and answers with what the person picked or with another idea they ask for. When it says that something failed, fix it in the copy and call show again; when it tells you to stop, use DrawScreen. Keep to the few decisions that matter and leave them out of your reply: the person sees the pictures. It is for screens of the product that run in a browser alone.";

fn choice() -> Schema {
    Schema::Object(vec![
        required(
            "name",
            Schema::String,
            "What is decided, in one or two words, such as List",
        ),
        required(
            "options",
            Schema::List(Box::new(Schema::String), 1, OPTIONS),
            "Two or three options that differ in structure, each named in one to three words, the one you recommend first",
        ),
        optional(
            "picked",
            Schema::String,
            "The option the person already picked, when the decision is settled",
        ),
    ])
}

pub fn schema() -> Schema {
    Schema::Object(vec![
        required(
            "action",
            Schema::Choice(&["prepare", "show"]),
            "prepare makes the copy, show takes the pictures and asks",
        ),
        optional(
            "repository",
            Schema::String,
            "The folder of the repository with the screen, when the task has more than one",
        ),
        optional(
            "install",
            Schema::String,
            "For show: the command that installs what the project needs, run in the copy, such as npm ci; leave it out when nothing is needed",
        ),
        optional(
            "serve",
            Schema::String,
            "For show: the command that serves the front end in the foreground at 127.0.0.1, run in the copy, such as npx vite --port 5173",
        ),
        optional("port", Schema::Integer, "For show: the port it serves"),
        optional(
            "path",
            Schema::String,
            "For show: the path of the screen, such as /orders",
        ),
        optional(
            "width",
            Schema::Integer,
            "For show: the width of the screen in pixels, such as 1280, or 390 for a phone",
        ),
        optional(
            "height",
            Schema::Integer,
            "For show: the height that shows what changes, such as 800",
        ),
        optional(
            "decisions",
            Schema::List(Box::new(choice()), 1, DECISIONS),
            "For show: what the person decides, the largest first",
        ),
    ])
}
