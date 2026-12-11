use super::{Ask, Preset, Signin};
use sys::tr;

pub const PRESET: Preset = Preset {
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
            header: || tr!("API key"),
            title: || {
                tr!(
                    "Datadog API key, kept hidden. In Datadog open Organization Settings › API Keys › New Key, named after this service so it can be revoked on its own"
                )
            },
            secret: true,
        },
        Ask {
            key: "DD_APP_KEY",
            header: || tr!("App key"),
            title: || {
                tr!(
                    "Datadog application key, kept hidden. An admin creates a service account with the Datadog Read Only Role in Organization Settings › Service Accounts, then New Key in its panel; it is shown only once"
                )
            },
            secret: true,
        },
    ],
    signin: Signin::Mcp(&[
        (
            "https://api.datadoghq.com",
            "https://mcp.datadoghq.com/v1/mcp",
        ),
        (
            "https://api.us3.datadoghq.com",
            "https://mcp.us3.datadoghq.com/v1/mcp",
        ),
        (
            "https://api.us5.datadoghq.com",
            "https://mcp.us5.datadoghq.com/v1/mcp",
        ),
        (
            "https://api.datadoghq.eu",
            "https://mcp.datadoghq.eu/v1/mcp",
        ),
        (
            "https://api.ap1.datadoghq.com",
            "https://mcp.ap1.datadoghq.com/v1/mcp",
        ),
        (
            "https://api.ap2.datadoghq.com",
            "https://mcp.ap2.datadoghq.com/v1/mcp",
        ),
        (
            "https://api.uk1.datadoghq.com",
            "https://mcp.uk1.datadoghq.com/v1/mcp",
        ),
    ]),
    signin_label: || tr!("Sign in with Datadog in the browser: its MCP server, as you"),
    token_label: || tr!("Use a service account: its API key and application key, the REST API"),
    gateway: "",
    probes: &[
        ("/api/v1/validate", || {
            tr!(
                "Datadog refused the API key. Copy the key itself from Organization Settings › API Keys: 32 characters, not its Key ID and not the application key, which has 40. If it is right, the organization may take API calls only from its own network (IP allowlist): connect from there or through the VPN."
            )
        }),
        ("/api/v1/monitor/search?per_page=1", || {
            tr!(
                "Datadog accepted the API key but refused the application key. Copy it again from the service account's panel (40 characters) and check that its role reads monitors (monitors_read)."
            )
        }),
    ],
    about: "The observability service (Datadog API). Monitors are GET /api/v1/monitor/search?query=<text>. A metric query is GET /api/v1/query?from=<epoch>&to=<epoch>&query=<query>. Logs are searched with POST /api/v2/logs/events/search with {\"filter\":{\"query\":\"service:<name> status:error\",\"from\":\"now-15m\",\"to\":\"now\"},\"page\":{\"limit\":50}}; a search is a read, it changes nothing.",
};
