use super::sign_on;
use std::path::Path;

fn read(sso: &str, url: &str) -> Result<Option<bool>, String> {
    let user = json::parse(&format!(r#"{{"server":{{"sso":{sso}}}}}"#)).unwrap();
    let found = sign_on(Path::new("/nowhere"), &user, Some(url))?;
    Ok(found.map(|found| found.posted()))
}

#[test]
fn the_settings_say_which_way_the_company_signs_in() {
    let oidc = r#"{"issuer":"https://id.acme.com","client":"a","everyone":"viewer"}"#;
    let saml = r#"{"saml":{"metadata":"https://id.acme.com/m"},"everyone":"viewer"}"#;
    assert_eq!(read(oidc, "https://a.b"), Ok(Some(false)));
    assert_eq!(read(saml, "https://a.b"), Ok(Some(true)));
    assert!(read(saml, "http://a.b").unwrap_err().contains("https://"));
    assert!(read(r#"{"saml":{}}"#, "https://a.b").is_err());
    let none = json::parse("{}").unwrap();
    assert!(
        sign_on(Path::new("/nowhere"), &none, None)
            .unwrap()
            .is_none()
    );
}
