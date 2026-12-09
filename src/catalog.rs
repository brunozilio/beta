pub struct Preset {
    pub name: &'static str,
    pub label: &'static str,
    pub url: &'static str,
    pub example: &'static str,
    pub token: &'static str,
    pub user: &'static str,
    pub header: &'static str,
    pub probe: &'static str,
    pub about: &'static str,
}

pub const CATALOG: [Preset; 4] = [
    Preset {
        name: "jira",
        label: "Jira",
        url: "",
        example: "https://jira.example.com",
        token: "JIRA_TOKEN",
        user: "JIRA_USER",
        header: "",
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
        probe: "/v1/me",
        about: "The design tool (Figma REST API). A file is GET /v1/files/<key>. Some frames of it are GET /v1/files/<key>/nodes?ids=<ids>. The comments are GET /v1/files/<key>/comments.",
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
        }
    }
}
