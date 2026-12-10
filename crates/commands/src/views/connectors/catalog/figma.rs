use super::{Ask, Preset, Signin};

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
        header: "Token",
        title: "Figma personal access token, kept hidden. In Figma open Settings › Security › Personal access tokens and create one with the file_content:read scope",
        secret: true,
    }],
    signin: Signin::None,
    signin_label: "",
    token_label: "",
    gateway: "",
    probes: &[("/v1/me", "")],
    about: "The design tool (Figma REST API). A file is GET /v1/files/<key>. Some frames of it are GET /v1/files/<key>/nodes?ids=<ids>. The comments are GET /v1/files/<key>/comments.",
};
