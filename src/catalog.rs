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
    pub probe: &'static str,
    pub about: &'static str,
}

pub const CATALOG: [Preset; 8] = [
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
        probe: "/rest/api/2/myself",
        about: "The tracker (Jira REST API v2). A task is GET /rest/api/2/issue/<id>. A search is GET /rest/api/2/search?jql=<query>. A comment is POST /rest/api/2/issue/<id>/comment with {\"body\":\"...\"}.",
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
        probe: "/healthcheck",
        about: "The test manager (Zephyr Scale Cloud API v2). Test cases of a project are GET /testcases?projectKey=<key>. A test case is created with POST /testcases with {\"projectKey\":\"...\",\"name\":\"...\"}, and linked to a task with POST /testcases/<key>/links/issues with {\"issueId\":<number>}. A result is POST /testexecutions with {\"projectKey\":\"...\",\"testCaseKey\":\"...\",\"testCycleKey\":\"...\",\"statusName\":\"Pass\"}.",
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
        probe: "/v1/me",
        about: "The design tool (Figma REST API). A file is GET /v1/files/<key>. Some frames of it are GET /v1/files/<key>/nodes?ids=<ids>. The comments are GET /v1/files/<key>/comments.",
    },
    Preset {
        name: "github",
        label: "GitHub",
        url: "https://api.github.com",
        example: "",
        token: "GITHUB_TOKEN",
        user: "",
        header: "",
        scheme: "",
        headers: &[
            ("Accept", "application/vnd.github+json"),
            ("X-GitHub-Api-Version", "2022-11-28"),
        ],
        probe: "/user",
        about: "The code host (GitHub REST API). A pull request is GET /repos/<owner>/<repo>/pulls/<number>; its files are /pulls/<number>/files and its reviews /pulls/<number>/reviews. The checks of a commit are GET /repos/<owner>/<repo>/commits/<sha>/check-runs. The pipeline runs are GET /repos/<owner>/<repo>/actions/runs?branch=<branch>, the jobs of one /actions/runs/<id>/jobs and the log of a job /actions/jobs/<id>/logs. A pull request is opened with POST /repos/<owner>/<repo>/pulls with {\"title\":\"...\",\"head\":\"...\",\"base\":\"...\",\"body\":\"...\"}. Never merge one.",
    },
    Preset {
        name: "sonarqube",
        label: "SonarQube",
        url: "",
        example: "https://sonarcloud.io",
        token: "SONAR_TOKEN",
        user: "",
        header: "",
        scheme: "",
        headers: &[],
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
        probe: "/api/v1/validate",
        about: "The observability service (Datadog API). Monitors are GET /api/v1/monitor/search?query=<text>. A metric query is GET /api/v1/query?from=<epoch>&to=<epoch>&query=<query>. Logs are searched with POST /api/v2/logs/events/search with {\"filter\":{\"query\":\"service:<name> status:error\",\"from\":\"now-15m\",\"to\":\"now\"},\"page\":{\"limit\":50}}; a search is a read, it changes nothing.",
    },
];

pub fn find(name: &str) -> Option<&'static Preset> {
    CATALOG.iter().find(|each| each.name == name)
}

#[cfg(test)]
mod tests {
    use super::CATALOG;

    #[test]
    fn every_preset_names_its_token_variable_a_probe_and_how_to_call_the_service() {
        for preset in &CATALOG {
            assert!(!preset.token.is_empty() && preset.probe.starts_with('/'));
            assert!(preset.about.contains("GET /"));
            assert!(preset.url.is_empty() != preset.example.is_empty());
            assert!(preset.scheme.is_empty() || !preset.user.is_empty());
        }
    }
}
