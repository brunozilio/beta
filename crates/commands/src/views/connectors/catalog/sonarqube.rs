use super::{Ask, Preset, Signin};

pub const PRESET: Preset = Preset {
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
    signin: Signin::None,
    signin_label: "",
    token_label: "",
    gateway: "",
    probes: &[("/api/users/current", "")],
    about: "The code quality service (SonarQube Web API). The quality gate of a pull request is GET /api/qualitygates/project_status?projectKey=<key>&pullRequest=<number>. Its open issues are GET /api/issues/search?componentKeys=<key>&pullRequest=<number>&resolved=false. Measures are GET /api/measures/component?component=<key>&metricKeys=coverage,bugs,vulnerabilities,code_smells. Projects are GET /api/components/search?qualifiers=TRK&q=<name>.",
};
