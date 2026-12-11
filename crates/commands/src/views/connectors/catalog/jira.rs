use super::{Ask, Preset, Signin};
use sys::tr;

pub const PRESET: Preset = Preset {
    name: "jira",
    label: "Jira",
    url: "",
    example: "https://jira.example.com",
    token: "JIRA_TOKEN",
    user: "JIRA_USER",
    header: "",
    scheme: "",
    headers: &[],
    places: &[],
    site: "",
    browser: "",
    asks: &[
        Ask {
            key: "JIRA_USER",
            header: || tr!("E-mail"),
            title: || {
                tr!(
                    "E-mail of the account that owns the token: the service account's e-mail in admin.atlassian.com, or your own for a personal API token"
                )
            },
            secret: false,
        },
        Ask {
            key: "JIRA_TOKEN",
            header: || tr!("Token"),
            title: || {
                tr!(
                    "Jira API token, kept hidden. In admin.atlassian.com open Directory › Service accounts, create one with the Jira app role and add it to the spaces it works in, then Create credentials › API token with the scopes read:jira-work write:jira-work; Atlassian shows it only once"
                )
            },
            secret: true,
        },
    ],
    signin: Signin::None,
    signin_label: || "",
    token_label: || "",
    gateway: "https://api.atlassian.com/ex/jira",
    probes: &[("/rest/api/2/myself", || "")],
    about: "The tracker (Jira REST API v2). A task is GET /rest/api/2/issue/<id>. A search is GET /rest/api/2/search?jql=<query>. A comment is POST /rest/api/2/issue/<id>/comment with {\"body\":\"...\"}. A field is changed with method PUT on /rest/api/2/issue/<id> with {\"fields\":{...}}. A status change lists the moves with GET /rest/api/2/issue/<id>/transitions, then POST /rest/api/2/issue/<id>/transitions with {\"transition\":{\"id\":\"...\"}}. A story is created with POST /rest/api/2/issue with {\"fields\":{\"project\":{\"key\":\"...\"},\"issuetype\":{\"name\":\"Story\"},\"summary\":\"...\",\"description\":\"...\"}}; the fields a type needs, an acceptance criteria field included, are GET /rest/api/2/issue/createmeta?projectKeys=<key>&expand=projects.issuetypes.fields (on Jira 9 and later GET /rest/api/2/issue/createmeta/<key>/issuetypes, then /rest/api/2/issue/createmeta/<key>/issuetypes/<type id>). A link such as a design is POST /rest/api/2/issue/<id>/remotelink with {\"object\":{\"url\":\"...\",\"title\":\"...\"}}. A file is sent with connector_attach to /rest/api/2/issue/<id>/attachments with the header `X-Atlassian-Token: no-check`. A link a person can open is <baseUrl>/browse/<key>, with baseUrl from GET /rest/api/2/serverInfo.",
};
