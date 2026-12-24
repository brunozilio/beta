use super::fields::{Field, Kind, SQUAD, may, must, query};
use super::{Action, Effect, Group, apart, tool};
use crate::autonomy::LEVELS;

const READS: (Group, Effect) = (Group::Manage, Effect::Reads);
const SETS: (Group, Effect) = (Group::Manage, Effect::Changes);
const ENDS: (Group, Effect) = (Group::Manage, Effect::Destroys);
const SIGN_IN: &str = "the company sign-in holds secrets, which never go through another AI";
const FOLDERS: &str = "The folders of its repositories on the server";
const CONTEXT: Field = may(
    "context",
    Kind::Text,
    "What its agents should know, up to 20000 characters",
);
const MEMBERS: Field = may(
    "members",
    Kind::Texts,
    "The ids of its members, from get_options",
);
const JIRA: Field = may("jira", Kind::Text, "The key of its Jira space");
const CONFLUENCE: Field = may("confluence", Kind::Text, "The key of its Confluence space");
const ZEPHYR: Field = may("zephyr", Kind::Text, "The key of its Zephyr project");
const LIMIT: Field = may(
    "limit",
    Kind::Whole,
    "What it means to spend in a month, in whole US dollars, or 0 for no limit; it only warns",
);
const AUTONOMY: Field = may(
    "autonomy",
    Kind::Pick(&LEVELS),
    "What its reviews do by themselves: merge sends the findings to the agent, fixes conflicts and failing checks and merges a low risk, fix does the same but never merges, off leaves all of it to a person; merge when never set",
);

pub const ALL: &[Action] = &[
    tool(
        "POST /api/projects",
        "create_squad",
        SETS,
        "Create a squad with the folders it works in.",
        &[
            must("name", Kind::Text, "Up to 80 characters"),
            must("folders", Kind::Texts, FOLDERS),
            CONTEXT,
            MEMBERS,
            JIRA,
            CONFLUENCE,
            ZEPHYR,
            LIMIT,
            AUTONOMY,
        ],
    ),
    tool(
        "PUT /api/projects/:id",
        "update_squad",
        SETS,
        "Change a squad. What is left out stays as it is.",
        &[
            SQUAD,
            may("name", Kind::Text, "Up to 80 characters"),
            may("folders", Kind::Texts, FOLDERS),
            CONTEXT,
            MEMBERS,
            JIRA,
            CONFLUENCE,
            ZEPHYR,
            LIMIT,
            AUTONOMY,
        ],
    ),
    tool(
        "GET /api/projects/:id/spent",
        "get_squad_spending",
        READS,
        "Read what a squad spent since a moment, its monthly limit and, for an administrator, who spent it.",
        &[
            SQUAD,
            query(
                "since",
                Kind::Whole,
                "Milliseconds since 1970, the start of the month",
            ),
        ],
    ),
    tool(
        "DELETE /api/projects/:id",
        "delete_squad",
        ENDS,
        "Delete a squad that has no open task.",
        &[SQUAD],
    ),
    tool(
        "GET /api/server",
        "get_server",
        READS,
        "Read how many tasks may plan and build at the same time, how many do, whether the queue of each is paused and whether tasks resume after a restart.",
        &[],
    ),
    tool(
        "GET /api/server/usage",
        "get_server_usage",
        READS,
        "Read the memory, processor and disk the server uses, and what each task and container takes.",
        &[],
    ),
    tool(
        "PUT /api/server",
        "set_task_limit",
        SETS,
        "Change how many tasks may plan or build at the same time on this server.",
        &[
            must("lane", Kind::Pick(&["planning", "working"]), "Which limit"),
            must("limit", Kind::Whole, "From 1 to 8, or 0 for no limit"),
        ],
    ),
    apart(
        "GET /api/server/updating",
        "Read by the page while the server updates, to know when it is back",
    ),
    tool(
        "GET /api/server/version",
        "get_server_version",
        READS,
        "Read which version the server runs, whether a newer one is out and when it updates by itself.",
        &[],
    ),
    tool(
        "PUT /api/server/version",
        "set_server_updates",
        SETS,
        "Say whether the server updates by itself, and when.",
        &[
            must("on", Kind::Flag, "Whether it updates by itself"),
            may(
                "when",
                Kind::Pick(&["idle", "night"]),
                "With no task running, or from 3 to 5 in the morning",
            ),
            may(
                "offset",
                Kind::Whole,
                "Minutes from the local time to UTC, for the night",
            ),
        ],
    ),
    tool(
        "POST /api/server/update",
        "update_server",
        SETS,
        "Update the server to the latest version once what runs finishes; nobody can change anything meanwhile.",
        &[],
    ),
    tool(
        "POST /api/server/update/now",
        "hurry_server_update",
        SETS,
        "Stop waiting for the tasks and update now; the ones cut carry on after it.",
        &[],
    ),
    tool(
        "DELETE /api/server/update",
        "cancel_server_update",
        (Group::Manage, Effect::Destroys),
        "Cancel the update that is waiting for the tasks to finish.",
        &[],
    ),
    tool(
        "PUT /api/server/restart",
        "set_task_recovery",
        SETS,
        "Say whether tasks cut by a restart of the server carry on by themselves.",
        &[must("resume", Kind::Flag, "Whether they carry on")],
    ),
    tool(
        "GET /api/people",
        "list_people",
        READS,
        "List who has access and their roles.",
        &[],
    ),
    tool(
        "PUT /api/people",
        "update_person",
        SETS,
        "Change either a person's role or whether their access is on.",
        &[
            must("name", Kind::Text, "The person's name, from list_people"),
            may(
                "role",
                Kind::Pick(&["viewer", "approver", "operator", "admin"]),
                "The new role",
            ),
            may("active", Kind::Flag, "Whether their access is on"),
        ],
    ),
    tool(
        "GET /api/permissions",
        "get_permissions",
        READS,
        "Read what people may connect of their own on this server.",
        &[],
    ),
    tool(
        "PUT /api/permissions",
        "set_permissions",
        SETS,
        "Change what people may connect of their own on this server.",
        &[
            may("tools", Kind::Flag, "Their own services"),
            may("shared", Kind::Flag, "The server's services"),
        ],
    ),
    tool(
        "GET /api/audit",
        "read_activity",
        READS,
        "Read who did what on this server, the newest first.",
        &[
            query("q", Kind::Text, "Words to look for"),
            query("who", Kind::Text, "A person's id"),
            query("did", Kind::Text, "One kind of action"),
            query(
                "outcome",
                Kind::Pick(&["done", "refused", "failed"]),
                "How it ended",
            ),
            query("since", Kind::Whole, "From this time on, in milliseconds"),
            query("until", Kind::Whole, "Before this time, in milliseconds"),
            query("before", Kind::Whole, "The next page, from the page before"),
        ],
    ),
    tool(
        "GET /api/spaces",
        "list_tracker_spaces",
        READS,
        "List the Jira, Confluence and Zephyr spaces a squad can follow.",
        &[],
    ),
    tool(
        "GET /api/folders",
        "list_folders",
        READS,
        "List the folders inside a folder of the server.",
        &[query(
            "path",
            Kind::Text,
            "The folder; the home when missing",
        )],
    ),
    tool(
        "POST /api/jira/sync",
        "import_issues",
        (Group::Work, Effect::Changes),
        "Import the issues the Jira query finds as tasks.",
        &[],
    ),
    tool(
        "PUT /api/jira/query",
        "set_issue_query",
        SETS,
        "Change the Jira query that says which issues become tasks, and import them.",
        &[must("jql", Kind::Text, "The JQL, up to 2000 characters")],
    ),
    tool(
        "POST /api/console",
        "run_console",
        ENDS,
        "Type a line in the server's console: a command that starts with / or a request to its agent.",
        &[must(
            "text",
            Kind::Text,
            "The line; never a password or a token",
        )],
    ),
    tool(
        "POST /api/console/stop",
        "stop_console",
        SETS,
        "Stop what the server's console is doing.",
        &[],
    ),
    tool(
        "DELETE /api/console",
        "clear_console",
        ENDS,
        "Clear the conversation of the server's console.",
        &[],
    ),
    apart(
        "POST /api/console/dialog",
        "a dialog may ask for a password or a token, which never goes through another AI",
    ),
    apart(
        "POST /api/people",
        "adding a person answers with their access key; an administrator does it in Settings, People",
    ),
    apart("GET /api/company", SIGN_IN),
    apart("PUT /api/company", SIGN_IN),
    apart("POST /api/company/token", SIGN_IN),
    apart("POST /api/company/test", SIGN_IN),
];
