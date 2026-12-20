use access::SignOn;
use json::Value;
use remote::journal;
use sdk::ports::{Clock, Http, Random};
use std::path::Path;
use std::sync::Arc;

fn saml(home: &Path, given: &Value, url: &str) -> Result<Arc<dyn SignOn>, String> {
    let settings = saml::Settings::read(given)?;
    let local = ["http://localhost:", "http://127.0.0.1:"];
    if !url.starts_with("https://") && !local.iter().any(|start| url.starts_with(start)) {
        return Err("server.sso.saml needs an https:// address in server.url".to_string());
    }
    let home = home.to_path_buf();
    let ports = saml::Ports {
        http: Arc::new(local::http::Http),
        files: Arc::new(local::files::Files),
        clock: Arc::new(local::clock::Clock),
        random: Arc::new(local::random::Random),
        noted: Arc::new(move |text: &str| journal::note(&home, text)),
    };
    let places = (
        format!("{url}/api/sso/metadata"),
        format!("{url}/api/sso/saml"),
    );
    Ok(Arc::new(saml::Saml::new(settings, places, ports)))
}

pub fn sign_on(
    home: &Path,
    user: &Value,
    url: Option<&str>,
) -> Result<Option<Arc<dyn SignOn>>, String> {
    let Some(given) = user.get("server").and_then(|server| server.get("sso")) else {
        return Ok(None);
    };
    let url = url.ok_or("server.sso needs server.url, the address people open")?;
    if given.get("saml").is_some() {
        return saml(home, given, url).map(Some);
    }
    let settings = sso::Settings::read(given, &super::site::variable)?;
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
