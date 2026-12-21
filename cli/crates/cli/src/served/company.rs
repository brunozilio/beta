use access::SignOn;
use json::Value;
use sdk::ports::{Clock, Http, Random};
use std::sync::Arc;

pub type Noted = Arc<dyn Fn(&str) + Send + Sync>;

pub struct Reach<'a> {
    pub secret: &'a dyn Fn(&str) -> Option<String>,
    pub noted: Noted,
}

fn saml(given: &Value, url: &str, noted: Noted) -> Result<Arc<dyn SignOn>, String> {
    let settings = saml::Settings::read(given)?;
    let local = ["http://localhost:", "http://127.0.0.1:"];
    if !url.starts_with("https://") && !local.iter().any(|start| url.starts_with(start)) {
        return Err("server.sso.saml needs an https:// address in server.url".to_string());
    }
    let ports = saml::Ports {
        http: Arc::new(local::http::Http),
        files: Arc::new(local::files::Files),
        clock: Arc::new(local::clock::Clock),
        random: Arc::new(local::random::Random),
        noted,
    };
    let places = (
        format!("{url}/api/sso/metadata"),
        format!("{url}/api/sso/saml"),
    );
    Ok(Arc::new(saml::Saml::new(settings, places, ports)))
}

pub fn sign_on(
    user: &Value,
    url: Option<&str>,
    reach: Reach,
) -> Result<Option<Arc<dyn SignOn>>, String> {
    let Some(given) = user.get("server").and_then(|server| server.get("sso")) else {
        return Ok(None);
    };
    let url = url.ok_or("server.sso needs server.url, the address people open")?;
    if given.get("saml").is_some() {
        return saml(given, url, reach.noted).map(Some);
    }
    let settings = sso::Settings::read(given, reach.secret)?;
    let ports = (
        Arc::new(local::http::Http) as Arc<dyn Http>,
        Arc::new(local::clock::Clock) as Arc<dyn Clock>,
        Arc::new(local::random::Random) as Arc<dyn Random>,
    );
    let oidc = sso::Oidc::new(settings, format!("{url}/api/sso/back"), ports);
    Ok(Some(Arc::new(oidc)))
}

#[cfg(test)]
mod tests;
