use super::fields::{Kind, may, must, query};
use super::{Action, Effect, Group, apart, tool};

const READS: (Group, Effect) = (Group::See, Effect::Reads);
const OWN: (Group, Effect) = (Group::Work, Effect::Changes);
const LOOKS: (Group, Effect) = (Group::Accounts, Effect::Reads);
const LINKS: (Group, Effect) = (Group::Accounts, Effect::Changes);
const UNLINKS: (Group, Effect) = (Group::Accounts, Effect::Destroys);
const SECRET: &str = "connecting an account may ask for a password or a token; connect_account gives the page where the person does it";
const PICTURE: &str = "a photo is chosen on the person's own device";

pub const ALL: &[Action] = &[
    tool(
        "GET /api/inbox",
        "get_inbox_marks",
        READS,
        "Read which inbox items the person has read or snoozed.",
        &[],
    ),
    tool(
        "POST /api/inbox/read",
        "mark_inbox_read",
        OWN,
        "Mark inbox items as read.",
        &[must("keys", Kind::Texts, "The items' keys, up to 100")],
    ),
    tool(
        "POST /api/inbox/snooze",
        "snooze_inbox_item",
        OWN,
        "Put an inbox item aside until a time, or wake it.",
        &[
            must("key", Kind::Text, "The item's key"),
            may(
                "until",
                Kind::Whole,
                "A time in milliseconds, at most 30 days ahead; missing wakes it",
            ),
        ],
    ),
    tool(
        "GET /api/tools",
        "list_tool_requests",
        LOOKS,
        "List the person's own requests to connect a tool or, for an administrator, those waiting for an answer.",
        &[],
    ),
    tool(
        "POST /api/tools",
        "request_tool",
        LINKS,
        "Ask an administrator to let the person connect a tool of their own.",
        &[
            must("tool", Kind::Text, "The tool's name, such as notion"),
            may(
                "url",
                Kind::Text,
                "The https:// address of an MCP server outside the catalog",
            ),
        ],
    ),
    tool(
        "GET /api/profile",
        "get_profile",
        READS,
        "Read the person's own profile.",
        &[],
    ),
    tool(
        "PUT /api/profile",
        "set_display_name",
        OWN,
        "Change the name the person is shown by.",
        &[must(
            "name",
            Kind::Text,
            "Up to 64 characters; empty for the username",
        )],
    ),
    tool(
        "PUT /api/profile/email",
        "set_email",
        OWN,
        "Change the person's email.",
        &[must("email", Kind::Text, "The email, or empty for none")],
    ),
    tool(
        "PUT /api/squad",
        "switch_squad",
        OWN,
        "Change the person's current squad, where new tasks go.",
        &[must("id", Kind::Text, "The squad's id, from list_squads")],
    ),
    tool(
        "GET /api/squad/files",
        "find_squad_files",
        READS,
        "Find files of the current squad's repositories by name, eight at most.",
        &[query("q", Kind::Text, "Part of the path")],
    ),
    tool(
        "GET /api/rules",
        "list_rules",
        READS,
        "List the rules that approve commands by themselves.",
        &[],
    ),
    tool(
        "DELETE /api/rules",
        "delete_rule",
        (Group::Approve, Effect::Destroys),
        "Remove a rule, so its command asks again.",
        &[
            must("project", Kind::Text, "The squad's id"),
            must("rule", Kind::Text, "The rule's id, from list_rules"),
        ],
    ),
    tool(
        "GET /api/accounts",
        "list_accounts",
        LOOKS,
        "List the connected AI providers and services, with their plans' use.",
        &[query(
            "of",
            Kind::Pick(&["server"]),
            "server for the ones everyone shares",
        )],
    ),
    tool(
        "GET /api/usage",
        "get_usage",
        LOOKS,
        "Read what the AI used: the tokens and the estimated cost by account, model, squad and task; an administrator reads everyone's.",
        &[
            query("who", Kind::Text, "A person's id, for an administrator"),
            query("squad", Kind::Text, "A squad's id"),
            query("account", Kind::Text, "An account, as this answers it"),
            query("model", Kind::Text, "A model, as this answers it"),
            query("since", Kind::Whole, "From this time on, in milliseconds"),
            query("until", Kind::Whole, "Before this time, in milliseconds"),
            query(
                "work",
                Kind::Pick(&["1"]),
                "1 adds what the agents did: tools, errors, cache, stops and pull requests",
            ),
        ],
    ),
    tool(
        "GET /api/github",
        "get_github",
        LOOKS,
        "See whether GitHub is connected, as whom, and the code to enter while it connects.",
        &[],
    ),
    tool(
        "POST /api/github",
        "connect_github",
        LINKS,
        "Start connecting the person's GitHub. The answer holds the page and the code to enter there.",
        &[],
    ),
    tool(
        "POST /api/github/cancel",
        "cancel_github",
        LINKS,
        "Give up a GitHub connection that is waiting.",
        &[],
    ),
    tool(
        "DELETE /api/github",
        "disconnect_github",
        UNLINKS,
        "Disconnect the person's GitHub.",
        &[],
    ),
    tool(
        "PUT /api/github/author",
        "set_commit_author",
        LINKS,
        "Change the name and the email that sign the commits of the person's tasks.",
        &[
            must(
                "name",
                Kind::Text,
                "Up to 64 characters; empty for the account's",
            ),
            must("email", Kind::Text, "The email, or empty for the account's"),
        ],
    ),
    tool(
        "GET /api/github/repos",
        "list_repositories",
        LOOKS,
        "List the GitHub repositories that can be added to a squad.",
        &[],
    ),
    tool(
        "POST /api/github/clone",
        "clone_repository",
        LINKS,
        "Clone a GitHub repository onto the server, to add it to a squad.",
        &[must("repo", Kind::Text, "The repository, as owner/name")],
    ),
    tool(
        "POST /api/folders/look",
        "check_folders",
        READS,
        "Check whether folders of the server exist and are repositories.",
        &[must("paths", Kind::Texts, "The folders' paths, up to 30")],
    ),
    apart("GET /api/mine", SECRET),
    apart("POST /api/mine", SECRET),
    apart("POST /api/mine/dialog", SECRET),
    apart("POST /api/mine/stop", SECRET),
    apart(
        "GET /api/words",
        "it holds the texts of the page, not anything of the person's",
    ),
    apart("GET /api/profile/photo", PICTURE),
    apart("PUT /api/profile/photo", PICTURE),
    apart("DELETE /api/profile/photo", PICTURE),
];
