use super::{Ask, Preset, Signin};
use sys::tr;

pub const PRESET: Preset = Preset {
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
        header: || tr!("Token"),
        title: || {
            tr!(
                "Zephyr Scale API token, kept hidden. Sign in to Jira as the user it acts as, open ⚙ › Apps › Zephyr API Access Tokens and generate one"
            )
        },
        secret: true,
    }],
    signin: Signin::None,
    signin_label: || "",
    token_label: || "",
    gateway: "",
    probes: &[("/healthcheck", || "")],
    about: "The test manager (Zephyr Scale Cloud API v2). Test cases of a project are GET /testcases?projectKey=<key>. A test case is created with POST /testcases with {\"projectKey\":\"...\",\"name\":\"...\"}, and linked to a task with POST /testcases/<key>/links/issues with {\"issueId\":<number>}. A result is POST /testexecutions with {\"projectKey\":\"...\",\"testCaseKey\":\"...\",\"testCycleKey\":\"...\",\"statusName\":\"Pass\"}. A test case or an execution is changed with method PUT on /testcases/<key> or /testexecutions/<key>, sending the whole object read before with the fields changed.",
};
