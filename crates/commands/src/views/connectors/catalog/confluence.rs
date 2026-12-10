use super::{Ask, Preset, Signin};

pub const PRESET: Preset = Preset {
    name: "confluence",
    label: "Confluence",
    url: "",
    example: "https://example.atlassian.net/wiki",
    token: "CONFLUENCE_TOKEN",
    user: "CONFLUENCE_USER",
    header: "",
    scheme: "",
    headers: &[],
    places: &[],
    site: "",
    browser: "",
    asks: &[
        Ask {
            key: "CONFLUENCE_USER",
            header: "E-mail",
            title: "E-mail of your Atlassian account",
            secret: false,
        },
        Ask {
            key: "CONFLUENCE_TOKEN",
            header: "Token",
            title: "Confluence API token, kept hidden. Create it at id.atlassian.com › Security › API tokens; Atlassian shows it only once",
            secret: true,
        },
    ],
    signin: Signin::None,
    signin_label: "",
    token_label: "",
    gateway: "",
    probes: &[("/rest/api/user/current", "")],
    about: "The wiki (Confluence REST API). A page is GET /rest/api/content/<id>?expand=body.storage. A search is GET /rest/api/content/search?cql=<query>.",
};
