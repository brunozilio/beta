use super::{AppSession, Ask, Preset, Signin};
use sys::tr;

pub const PRESET: Preset = Preset {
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
        header: || tr!("Token"),
        title: || {
            tr!(
                "Figma personal access token, kept hidden. In Figma open Settings › Security › Personal access tokens and create one with the file_content:read scope"
            )
        },
        secret: true,
    }],
    signin: Signin::Session(&AppSession {
        site: "https://www.figma.com",
        start: "/api/session/app_auth",
        asked: r#"{"app_type":"desktop"}"#,
        grant: "/app_auth/{id}/grant?desktop_protocol=figma",
        caught: "/api/session/app_auth/{id}/grant*",
        redeem: "/api/session/app_auth/redeem",
        state: "/api/session/state",
        user: "/api/user/state?fuid={fuid}",
        renames: &[
            (
                "(?:o )?aplicativo (?:para |de )?(?:desktop|computador)",
                "o {name}",
            ),
            ("(?:la )?aplicaci[oó]n de escritorio", "{name}"),
            ("(?:the )?(?:Figma )?desktop app", "{name}"),
        ],
        key: "FIGMA_SESSION",
        headers: &[
            ("Cookie", "$FIGMA_SESSION"),
            ("X-Csrf-Bypass", "yes"),
            ("Accept", "application/json"),
        ],
    }),
    signin_label: || tr!("Sign in with Figma: your own account, as Figma's desktop app does"),
    token_label: || tr!("Use a personal access token"),
    gateway: "",
    probes: &[("/v1/me", || "")],
    about: "The design tool (Figma REST API). A file is GET /v1/files/<key>. Some frames of it are GET /v1/files/<key>/nodes?ids=<ids>. The comments are GET /v1/files/<key>/comments.",
};
