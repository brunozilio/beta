use super::scan::Found;
use json::Value;

const LOCAL: [&str; 8] = [
    "localhost",
    "127.",
    "0.0.0.0",
    "example.",
    ".example",
    ".local",
    ".test",
    ".invalid",
];

const PLACEHOLDERS: [&str; 8] = [
    "test",
    "fake",
    "dummy",
    "sample",
    "mock",
    "example",
    "john doe",
    "1234567890",
];

pub fn token(text: &str) -> Option<Found> {
    tokens(text).into_iter().next()
}

pub fn tokens(text: &str) -> Vec<Found> {
    text.split(|letter: char| {
        !(letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-' | '.'))
    })
    .filter_map(real)
    .collect()
}

fn real(word: &str) -> Option<Found> {
    let parts: Vec<&str> = word.split('.').collect();
    let [head, body, signature] = parts.as_slice() else {
        return None;
    };
    if !head.starts_with("eyJ") || !body.starts_with("eyJ") || signature.len() < 16 {
        return None;
    }
    let bytes = encoding::base64::decode(body).ok()?;
    let claims = json::parse(&String::from_utf8(bytes).ok()?).ok()?;
    if claims.get("role").and_then(Value::as_str) == Some("anon") || made_up(&claims) {
        return None;
    }
    let issuer = ["iss", "aud"]
        .iter()
        .find_map(|key| claims.get(key).and_then(Value::as_str));
    let shown = match issuer.map(host) {
        Some(None) => return None,
        Some(Some(host)) => format!("eyJ… ({} characters, issued by {host})", word.len()),
        None => format!("eyJ… ({} characters, no issuer)", word.len()),
    };
    Some(Found {
        label: "JSON Web Token",
        shown,
        value: word.to_string(),
    })
}

fn made_up(claims: &Value) -> bool {
    let Value::Object(pairs) = claims else {
        return false;
    };
    pairs.iter().any(|(_, value)| {
        let said = match value {
            Value::String(text) => text.to_lowercase(),
            other => other.to_json(),
        };
        PLACEHOLDERS.iter().any(|each| said.contains(each))
    })
}

fn host(address: &str) -> Option<String> {
    let rest = match address.split_once("://") {
        Some(("https", rest)) => rest,
        Some(_) => return None,
        None => address,
    };
    let host = rest
        .split(['/', ':'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let local = LOCAL.iter().any(|each| host.contains(each));
    (!host.is_empty() && !local).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::token;

    fn jwt(claims: &str) -> String {
        let head = encoding::base64::encode_url(br#"{"alg":"RS256","typ":"JWT"}"#);
        let body = encoding::base64::encode_url(claims.as_bytes());
        format!("{head}.{body}.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c")
    }

    #[test]
    fn a_token_issued_by_a_real_service_or_a_service_role_key_is_found() {
        for claims in [
            r#"{"iss":"https://acme.auth0.com/","sub":"auth0|1","exp":1999999999}"#,
            r#"{"iss":"https://cognito-idp.us-east-1.amazonaws.com/us-east-1_x"}"#,
            r#"{"aud":"https://api.acme.io","sub":"1"}"#,
            r#"{"iss":"supabase","role":"service_role"}"#,
            r#"{"iss":"my-app","sub":"8f3a2c"}"#,
            r#"{"sub":"8f3a2c","exp":1999999999}"#,
        ] {
            let found = token(&format!("Authorization: Bearer {}", jwt(claims)));
            assert_eq!(
                found.map(|each| each.label),
                Some("JSON Web Token"),
                "{claims}"
            );
        }
    }

    #[test]
    fn example_local_and_test_tokens_pass() {
        let classic = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
        assert!(token(classic).is_none());
        for claims in [
            r#"{"iss":"http://localhost:8080/realms/dev"}"#,
            r#"{"iss":"https://localhost:8443"}"#,
            r#"{"iss":"https://auth.example.com"}"#,
            r#"{"iss":"https://auth.test-env.acme.io"}"#,
            r#"{"iss":"https://keycloak.local/realms/x"}"#,
            r#"{"iss":"supabase","role":"anon"}"#,
            r#"{"sub":"42","name":"Test User"}"#,
            r#"{"iss":"https://acme.auth0.com/","email":"dev@example.com"}"#,
        ] {
            assert!(token(&jwt(claims)).is_none(), "{claims}");
        }
    }

    #[test]
    fn a_token_without_an_issuer_says_so() {
        let found = token(&jwt(r#"{"sub":"8f3a2c"}"#)).unwrap();
        assert!(found.shown.ends_with("no issuer)"), "{}", found.shown);
    }

    #[test]
    fn the_shown_form_names_the_issuer_and_never_the_token() {
        let text = jwt(r#"{"iss":"https://acme.auth0.com/"}"#);
        let found = token(&text).unwrap();
        assert!(found.shown.contains("issued by acme.auth0.com"));
        assert!(!found.shown.contains(&text[4..20]));
    }
}
