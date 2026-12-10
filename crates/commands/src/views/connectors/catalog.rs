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
    pub probe: &'static str,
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
        probe: "/rest/api/2/myself",
        about: "The tracker (Jira REST API v2). A task is GET /rest/api/2/issue/<id>. A search is GET /rest/api/2/search?jql=<query>. A comment is POST /rest/api/2/issue/<id>/comment with {\"body\":\"...\"}. A field is changed with method PUT on /rest/api/2/issue/<id> with {\"fields\":{...}}. A status change lists the moves with GET /rest/api/2/issue/<id>/transitions, then POST /rest/api/2/issue/<id>/transitions with {\"transition\":{\"id\":\"...\"}}. A story is created with POST /rest/api/2/issue with {\"fields\":{\"project\":{\"key\":\"...\"},\"issuetype\":{\"name\":\"Story\"},\"summary\":\"...\",\"description\":\"...\"}}; the fields a type needs, an acceptance criteria field included, are GET /rest/api/2/issue/createmeta?projectKeys=<key>&expand=projects.issuetypes.fields (on Jira 9 and later GET /rest/api/2/issue/createmeta/<key>/issuetypes, then /rest/api/2/issue/createmeta/<key>/issuetypes/<type id>). A link such as a design is POST /rest/api/2/issue/<id>/remotelink with {\"object\":{\"url\":\"...\",\"title\":\"...\"}}. A file is sent with connector_attach to /rest/api/2/issue/<id>/attachments with the header `X-Atlassian-Token: no-check`.",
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
        places: &[],
        site: "",
        browser: "",
        probe: "/healthcheck",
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
        probe: "/rest/api/user/current",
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
        probe: "/v1/me",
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
        probe: "/api/users/current",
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
        places: &[],
        site: "",
        browser: "",
        probe: "/appsec/v1/applications?page=0&size=1",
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
        places: &[],
        site: "",
        browser: "",
        probe: "/api/v1/validate",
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
    fn every_preset_names_its_token_variable_a_probe_and_how_to_call_the_service() {
        for preset in &CATALOG {
            assert!(!preset.token.is_empty() && preset.probe.starts_with('/'));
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
        }
    }
}
