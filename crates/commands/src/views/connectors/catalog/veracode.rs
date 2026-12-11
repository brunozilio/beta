use super::{Ask, Preset, Signin};
use sys::tr;

pub const PRESET: Preset = Preset {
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
            header: || tr!("API ID"),
            title: || tr!("Veracode API ID, from your account menu › API Credentials"),
            secret: false,
        },
        Ask {
            key: "VERACODE_API_KEY",
            header: || tr!("API key"),
            title: || {
                tr!(
                    "Veracode API key, kept hidden; it is shown with the API ID when the credentials are generated"
                )
            },
            secret: true,
        },
    ],
    signin: Signin::None,
    signin_label: || "",
    token_label: || "",
    gateway: "",
    probes: &[("/appsec/v1/applications?page=0&size=1", || "")],
    about: "The security scanner (Veracode REST API, read only). Applications are GET /appsec/v1/applications?name=<name>. The findings of one are GET /appsec/v2/applications/<guid>/findings?scan_type=STATIC&violates_policy=true, with scan_type STATIC, DYNAMIC or SCA.",
};
