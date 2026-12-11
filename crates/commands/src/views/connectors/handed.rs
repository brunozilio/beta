use super::catalog::{Handed, Preset};
use super::connect::{self, Secret};
use super::connecting;
use super::signin::parts;
use crate::app::App;
use builtin::ai_providers::support::oauth::form;
use harness::Host;
use json::Value;
use sdk::ports::Handoff;
use sys::tr;

pub fn signed(app: &mut App, preset: &Preset, handed: &Handed, base: &str) -> Result<(), String> {
    let base = base.trim().trim_end_matches('/').to_string();
    let host = app.host;
    let mut token = None;
    let title = tr!("Connect {}", preset.label);
    let finished = app.console.signing(&title, host.callback, &mut || {
        token = Some(taken(host, handed, &base));
    });
    app.console.withdraw()?;
    let (true, Some(token)) = (finished?, token) else {
        return Ok(());
    };
    let values = vec![(preset.token.to_string(), token?)];
    connecting(app, &preset.label, |app| {
        connect::connect(app, &preset.name, (&base, ""), Secret::Kept(values))
    })
}

pub fn handoff(handed: &Handed, base: &str) -> Handoff {
    Handoff {
        origin: parts(base).0.to_string(),
        status: handed.status.to_string(),
        told: handed.told.replace("{name}", sys::brand::name()),
        path: handed.path.to_string(),
    }
}

pub fn opened(handed: &Handed, base: &str, port: u16) -> String {
    let (name, port_name) = &handed.query;
    let port = port.to_string();
    let query = form(&[(name.as_str(), sys::brand::name()), (port_name, &port)]);
    format!("{base}{}?{query}", handed.opens)
}

pub fn token(handed: &Handed, body: &str) -> Result<String, String> {
    let answer = json::parse(body).unwrap_or(Value::Null);
    let found = answer
        .get(&handed.field)
        .and_then(Value::as_str)
        .map(str::trim);
    let found = found.filter(|token| !token.is_empty() && !token.contains(char::is_whitespace));
    found
        .map(str::to_string)
        .ok_or_else(|| tr!("the page handed over no token; connect again").to_string())
}

fn taken(host: &Host, handed: &Handed, base: &str) -> Result<String, String> {
    let (from, to) = handed.ports;
    let listened = (from..=to).find_map(|port| host.callback.listen(port, &handed.path).ok());
    let listened = listened.ok_or_else(|| {
        tr!(
            "the ports {} to {} are all taken on this computer; close what uses them and connect again",
            from,
            to
        )
    })?;
    host.browser
        .open(&opened(handed, base, listened.port), None)?;
    let body = host
        .callback
        .handed(listened.listener, &handoff(handed, base))?;
    token(handed, &body)
}

#[cfg(test)]
mod tests {
    use super::super::catalog::Signin;
    use super::super::catalog::testing::find;
    use super::{handoff, opened, token};

    #[test]
    fn sonarqube_is_opened_on_its_own_page_and_takes_the_token_only_from_its_origin() {
        let Signin::Handed(handed) = &find("sonarqube").unwrap().signin else {
            panic!("SonarQube signs in by handing over a token");
        };
        let url = opened(handed, "https://sonar.test/sonar", 64121);
        assert!(url.starts_with("https://sonar.test/sonar/sonarlint/auth?ideName="));
        assert!(url.ends_with("&port=64121"), "{url}");
        let given = handoff(handed, "https://sonar.test/sonar");
        assert_eq!(given.origin, "https://sonar.test");
        assert!(given.told.contains(r#""needsToken":true"#));
        assert!(!given.told.contains("{name}"));
        assert_eq!(
            token(handed, r#"{"token":" squ_1 "}"#),
            Ok("squ_1".to_string())
        );
        assert!(token(handed, r#"{"token":""}"#).is_err());
        assert!(token(handed, "not json").is_err());
    }
}
