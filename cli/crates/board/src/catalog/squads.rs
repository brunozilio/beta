use super::fields::{Field, Kind, SQUAD, may, must, query};
use super::{Action, Effect, Group, tool};
use crate::autonomy::LEVELS;

const READS: (Group, Effect) = (Group::Manage, Effect::Reads);
const SETS: (Group, Effect) = (Group::Manage, Effect::Changes);
const ENDS: (Group, Effect) = (Group::Manage, Effect::Destroys);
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
];
