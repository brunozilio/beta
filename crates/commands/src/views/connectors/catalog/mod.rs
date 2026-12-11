mod confluence;
mod datadog;
mod figma;
mod jira;
mod sonarqube;
mod veracode;
mod watches;
mod zephyr;

pub use watches::{WATCHES, Watching, watching};

pub type Text = fn() -> &'static str;

pub struct Ask {
    pub key: &'static str,
    pub header: Text,
    pub title: Text,
    pub secret: bool,
}

pub struct Handed {
    pub ports: (u16, u16),
    pub opens: &'static str,
    pub query: (&'static str, &'static str),
    pub status: &'static str,
    pub told: &'static str,
    pub path: &'static str,
    pub field: &'static str,
}

pub struct AppSession {
    pub site: &'static str,
    pub start: &'static str,
    pub asked: &'static str,
    pub grant: &'static str,
    pub caught: &'static str,
    pub redeem: &'static str,
    pub state: &'static str,
    pub user: &'static str,
    pub renames: &'static [(&'static str, &'static str)],
    pub key: &'static str,
    pub headers: &'static [(&'static str, &'static str)],
}

pub enum Signin {
    None,
    Mcp(&'static [(&'static str, &'static str)]),
    Handed(&'static Handed),
    Session(&'static AppSession),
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
    pub signin: Signin,
    pub signin_label: Text,
    pub token_label: Text,
    pub gateway: &'static str,
    pub probes: &'static [(&'static str, Text)],
    pub about: &'static str,
}

pub const CATALOG: [Preset; 7] = [
    jira::PRESET,
    zephyr::PRESET,
    confluence::PRESET,
    figma::PRESET,
    sonarqube::PRESET,
    veracode::PRESET,
    datadog::PRESET,
];

pub fn find(name: &str) -> Option<&'static Preset> {
    CATALOG.iter().find(|each| each.name == name)
}

fn session_key(preset: &Preset) -> &'static str {
    match preset.signin {
        Signin::Session(session) => session.key,
        _ => "",
    }
}

pub fn secrets() -> Vec<&'static str> {
    let named = CATALOG
        .iter()
        .flat_map(|each| [each.token, each.user, session_key(each)]);
    let headers = CATALOG.iter().flat_map(|each| each.headers.iter());
    let headers = headers.filter_map(|(_, value)| value.strip_prefix('$'));
    named
        .chain(headers)
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{CATALOG, Signin, secrets};

    #[test]
    fn the_secrets_are_every_variable_a_preset_reads() {
        let all = secrets();
        assert!(
            ["JIRA_TOKEN", "JIRA_USER", "DD_APP_KEY", "FIGMA_SESSION"]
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

    #[test]
    fn every_sign_in_names_its_way_and_where_it_signs_in() {
        for preset in &CATALOG {
            let fixed = preset.places.iter().filter(|(_, url)| !url.is_empty());
            match preset.signin {
                Signin::None => assert!((preset.signin_label)().is_empty()),
                Signin::Mcp(servers) => {
                    assert!(!(preset.signin_label)().is_empty());
                    let served = |place: &str| servers.iter().any(|(api, _)| *api == place);
                    assert!(fixed.clone().all(|(_, url)| served(url)));
                    assert!(servers.iter().all(|(_, url)| url.starts_with("https://")));
                }
                Signin::Session(session) => {
                    assert!(
                        !(preset.signin_label)().is_empty() && session.site.starts_with("https://")
                    );
                    let sent = session.headers.iter().map(|(_, value)| *value);
                    let named = sent.filter_map(|value| value.strip_prefix('$'));
                    assert!(named.into_iter().all(|key| key == session.key));
                    assert!(
                        [session.grant, session.caught]
                            .iter()
                            .all(|path| path.contains("{id}"))
                    );
                }
                Signin::Handed(handed) => {
                    assert!(
                        !(preset.signin_label)().is_empty() && handed.ports.0 <= handed.ports.1
                    );
                    let paths = [handed.opens, handed.status, handed.path];
                    assert!(paths.iter().all(|path| path.starts_with('/')));
                    assert!(json::parse(&handed.told.replace("{name}", "beta")).is_ok());
                }
            }
        }
    }
}
