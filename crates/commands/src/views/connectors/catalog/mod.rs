mod watches;

pub use watches::{WATCHES, Watching, watching};

pub struct Ask {
    pub key: &'static str,
    pub header: &'static str,
    pub title: &'static str,
    pub secret: bool,
}

pub struct Preset {
    pub name: &'static str,
    pub label: &'static str,
    pub url: &'static str,
    pub example: &'static str,
    pub token: &'static str,
    pub user: &'static str,
    pub header: &'static str,
    pub scheme: &'static str,
    pub headers: &'static [(&'static str, &'static str)],
    pub places: &'static [(&'static str, &'static str)],
    pub site: &'static str,
    pub browser: &'static str,
    pub asks: &'static [Ask],
    pub gateway: &'static str,
    pub probes: &'static [(&'static str, &'static str)],
    pub about: &'static str,
}

pub const CATALOG: [Preset; 7] = [
    Preset {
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
                header: "E-mail",
                title: "E-mail of the account that owns the token: the service account's e-mail in admin.atlassian.com, or your own for a personal API token",
                secret: false,
            },
            Ask {
                key: "JIRA_TOKEN",
                header: "Token",
                title: "Jira API token, kept hidden. In admin.atlassian.com open Directory › Service accounts, create one with the Jira app role and add it to the spaces it works in, then Create credentials › API token with the scopes read:jira-work write:jira-work; Atlassian shows it only once",
                secret: true,
            },
        ],
        gateway: "https://api.atlassian.com/ex/jira",
        probes: &[("/rest/api/2/myself", "")],
        about: "The tracker (Jira REST API v2). A task is GET /rest/api/2/issue/<id>. A search is GET /rest/api/2/search?jql=<query>. A comment is POST /rest/api/2/issue/<id>/comment with {\"body\":\"...\"}. A field is changed with method PUT on /rest/api/2/issue/<id> with {\"fields\":{...}}. A status change lists the moves with GET /rest/api/2/issue/<id>/transitions, then POST /rest/api/2/issue/<id>/transitions with {\"transition\":{\"id\":\"...\"}}. A story is created with POST /rest/api/2/issue with {\"fields\":{\"project\":{\"key\":\"...\"},\"issuetype\":{\"name\":\"Story\"},\"summary\":\"...\",\"description\":\"...\"}}; the fields a type needs, an acceptance criteria field included, are GET /rest/api/2/issue/createmeta?projectKeys=<key>&expand=projects.issuetypes.fields (on Jira 9 and later GET /rest/api/2/issue/createmeta/<key>/issuetypes, then /rest/api/2/issue/createmeta/<key>/issuetypes/<type id>). A link such as a design is POST /rest/api/2/issue/<id>/remotelink with {\"object\":{\"url\":\"...\",\"title\":\"...\"}}. A file is sent with connector_attach to /rest/api/2/issue/<id>/attachments with the header `X-Atlassian-Token: no-check`. A link a person can open is <baseUrl>/browse/<key>, with baseUrl from GET /rest/api/2/serverInfo.",
    },
    Preset {
        name: "zephyr",
        label: "Zephyr Scale",
        url: "https://api.zephyrscale.smartbear.com/v2",
        example: "",
        token: "ZEPHYR_TOKEN",
        user: "",
        header: "",
        scheme: "",
        headers: &[],
        places: &[
            (
                "Zephyr Scale Cloud, US",
                "https://api.zephyrscale.smartbear.com/v2",
            ),
            (
                "Zephyr Scale Cloud, EU",
                "https://eu.api.zephyrscale.smartbear.com/v2",
            ),
        ],
        site: "",
        browser: "",
        asks: &[Ask {
            key: "ZEPHYR_TOKEN",
            header: "Token",
            title: "Zephyr Scale API token, kept hidden. Sign in to Jira as the user it acts as, open ⚙ › Apps › Zephyr API Access Tokens and generate one",
            secret: true,
        }],
        gateway: "",
        probes: &[("/healthcheck", "")],
        about: "The test manager (Zephyr Scale Cloud API v2). Test cases of a project are GET /testcases?projectKey=<key>. A test case is created with POST /testcases with {\"projectKey\":\"...\",\"name\":\"...\"}, and linked to a task with POST /testcases/<key>/links/issues with {\"issueId\":<number>}. A result is POST /testexecutions with {\"projectKey\":\"...\",\"testCaseKey\":\"...\",\"testCycleKey\":\"...\",\"statusName\":\"Pass\"}. A test case or an execution is changed with method PUT on /testcases/<key> or /testexecutions/<key>, sending the whole object read before with the fields changed.",
    },
    Preset {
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
        gateway: "",
        probes: &[("/rest/api/user/current", "")],
        about: "The wiki (Confluence REST API). A page is GET /rest/api/content/<id>?expand=body.storage. A search is GET /rest/api/content/search?cql=<query>.",
    },
    Preset {
        name: "figma",
        label: "Figma",
        url: "https://api.figma.com",
        example: "",
        token: "FIGMA_TOKEN",
        user: "",
        header: "X-Figma-Token",
        scheme: "",
        headers: &[],
        places: &[],
        site: "https://www.figma.com",
        browser: "The design tool, through the person's own Figma session in the browser. Open the file or frame link the task gives with tabs_create_mcp. Read layer names and texts with get_page_text and read_page, take a screenshot of a frame to compare it with the screen that was built, and turn on Dev Mode (Shift+D) to read sizes, colors, spacing and component properties. Change nothing in the file.",
        asks: &[Ask {
            key: "FIGMA_TOKEN",
            header: "Token",
            title: "Figma personal access token, kept hidden. In Figma open Settings › Security › Personal access tokens and create one with the file_content:read scope",
            secret: true,
        }],
        gateway: "",
        probes: &[("/v1/me", "")],
        about: "The design tool (Figma REST API). A file is GET /v1/files/<key>. Some frames of it are GET /v1/files/<key>/nodes?ids=<ids>. The comments are GET /v1/files/<key>/comments.",
    },
    Preset {
        name: "sonarqube",
        label: "SonarQube",
        url: "",
        example: "https://sonar.example.com",
        token: "SONAR_TOKEN",
        user: "",
        header: "",
        scheme: "",
        headers: &[],
        places: &[
            ("SonarQube Cloud", "https://sonarcloud.io"),
            ("SonarQube Cloud US", "https://sonarqube.us"),
            ("Self-hosted SonarQube Server", ""),
        ],
        site: "",
        browser: "",
        asks: &[Ask {
            key: "SONAR_TOKEN",
            header: "Token",
            title: "SonarQube token, kept hidden. In SonarQube open My Account › Security and generate a user token",
            secret: true,
        }],
        gateway: "",
        probes: &[("/api/users/current", "")],
        about: "The code quality service (SonarQube Web API). The quality gate of a pull request is GET /api/qualitygates/project_status?projectKey=<key>&pullRequest=<number>. Its open issues are GET /api/issues/search?componentKeys=<key>&pullRequest=<number>&resolved=false. Measures are GET /api/measures/component?component=<key>&metricKeys=coverage,bugs,vulnerabilities,code_smells. Projects are GET /api/components/search?qualifiers=TRK&q=<name>.",
    },
    Preset {
        name: "veracode",
        label: "Veracode",
        url: "https://api.veracode.com",
        example: "",
        token: "VERACODE_API_KEY",
        user: "VERACODE_API_ID",
        header: "",
        scheme: "veracode",
        headers: &[],
        places: &[
            ("Veracode, commercial region", "https://api.veracode.com"),
            ("Veracode EU", "https://api.veracode.eu"),
            ("Veracode FedRAMP", "https://api.veracode.us"),
        ],
        site: "",
        browser: "",
        asks: &[
            Ask {
                key: "VERACODE_API_ID",
                header: "API ID",
                title: "Veracode API ID, from your account menu › API Credentials",
                secret: false,
            },
            Ask {
                key: "VERACODE_API_KEY",
                header: "API key",
                title: "Veracode API key, kept hidden; it is shown with the API ID when the credentials are generated",
                secret: true,
            },
        ],
        gateway: "",
        probes: &[("/appsec/v1/applications?page=0&size=1", "")],
        about: "The security scanner (Veracode REST API, read only). Applications are GET /appsec/v1/applications?name=<name>. The findings of one are GET /appsec/v2/applications/<guid>/findings?scan_type=STATIC&violates_policy=true, with scan_type STATIC, DYNAMIC or SCA.",
    },
    Preset {
        name: "datadog",
        label: "Datadog",
        url: "https://api.datadoghq.com",
        example: "",
        token: "DD_API_KEY",
        user: "",
        header: "DD-API-KEY",
        scheme: "",
        headers: &[("DD-APPLICATION-KEY", "$DD_APP_KEY")],
        places: &[
            (
                "Datadog US1, app.datadoghq.com",
                "https://api.datadoghq.com",
            ),
            (
                "Datadog US3, us3.datadoghq.com",
                "https://api.us3.datadoghq.com",
            ),
            (
                "Datadog US5, us5.datadoghq.com",
                "https://api.us5.datadoghq.com",
            ),
            ("Datadog EU1, app.datadoghq.eu", "https://api.datadoghq.eu"),
            (
                "Datadog AP1, ap1.datadoghq.com",
                "https://api.ap1.datadoghq.com",
            ),
            (
                "Datadog AP2, ap2.datadoghq.com",
                "https://api.ap2.datadoghq.com",
            ),
            (
                "Datadog UK1, uk1.datadoghq.com",
                "https://api.uk1.datadoghq.com",
            ),
        ],
        site: "",
        browser: "",
        asks: &[
            Ask {
                key: "DD_API_KEY",
                header: "API key",
                title: "Datadog API key, kept hidden. In Datadog open Organization Settings › API Keys › New Key, named after this service so it can be revoked on its own",
                secret: true,
            },
            Ask {
                key: "DD_APP_KEY",
                header: "App key",
                title: "Datadog application key, kept hidden. An admin creates a service account with the Datadog Read Only Role in Organization Settings › Service Accounts, then New Key in its panel; it is shown only once",
                secret: true,
            },
        ],
        gateway: "",
        probes: &[
            (
                "/api/v1/validate",
                "Datadog refused the API key. Copy the key itself from Organization Settings › API Keys: 32 characters, not its Key ID and not the application key, which has 40. If it is right, the organization may take API calls only from its own network (IP allowlist): connect from there or through the VPN.",
            ),
            (
                "/api/v1/monitor/search?per_page=1",
                "Datadog accepted the API key but refused the application key. Copy it again from the service account's panel (40 characters) and check that its role reads monitors (monitors_read).",
            ),
        ],
        about: "The observability service (Datadog API). Monitors are GET /api/v1/monitor/search?query=<text>. A metric query is GET /api/v1/query?from=<epoch>&to=<epoch>&query=<query>. Logs are searched with POST /api/v2/logs/events/search with {\"filter\":{\"query\":\"service:<name> status:error\",\"from\":\"now-15m\",\"to\":\"now\"},\"page\":{\"limit\":50}}; a search is a read, it changes nothing.",
    },
];

pub fn find(name: &str) -> Option<&'static Preset> {
    CATALOG.iter().find(|each| each.name == name)
}

pub fn secrets() -> Vec<&'static str> {
    let named = CATALOG.iter().flat_map(|each| [each.token, each.user]);
    let headers = CATALOG.iter().flat_map(|each| each.headers.iter());
    let headers = headers.filter_map(|(_, value)| value.strip_prefix('$'));
    named
        .chain(headers)
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{CATALOG, secrets};

    #[test]
    fn the_secrets_are_every_variable_a_preset_reads() {
        let all = secrets();
        assert!(
            ["JIRA_TOKEN", "JIRA_USER", "DD_APP_KEY"]
                .iter()
                .all(|name| all.contains(name))
        );
        assert!(!all.contains(&""));
    }

    #[test]
    fn every_preset_asks_for_each_secret_it_sends_and_says_how_to_call_the_service() {
        for preset in &CATALOG {
            let probed = preset.probes.iter().all(|(path, _)| path.starts_with('/'));
            assert!(!preset.token.is_empty() && !preset.probes.is_empty() && probed);
            assert!(preset.about.contains("GET /"));
            assert!(preset.url.is_empty() != preset.example.is_empty());
            assert!(preset.scheme.is_empty() || !preset.user.is_empty());
            assert!(preset.browser.is_empty() == preset.site.is_empty());
            let asked = preset
                .places
                .iter()
                .filter(|(_, url)| url.is_empty())
                .count();
            assert!(asked == 0 || !preset.example.is_empty());
            let asks = |key: &str| preset.asks.iter().any(|ask| ask.key == key);
            let hidden = |key: &str| preset.asks.iter().any(|ask| ask.key == key && ask.secret);
            assert!(hidden(preset.token) && (preset.user.is_empty() || asks(preset.user)));
            let named = preset
                .headers
                .iter()
                .filter_map(|(_, value)| value.strip_prefix('$'));
            assert!(named.into_iter().all(hidden));
        }
    }
}
