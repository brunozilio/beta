use crate::ai_providers::support::oauth::form;
use json::Value;
use sdk::ports::{Http, Vault};

const EARLY_MS: i64 = 60_000;

#[derive(Clone, PartialEq, Eq, Default)]
pub struct Grant {
    pub access: String,
    pub refresh: String,
    pub expires_ms: i64,
    pub token_url: String,
    pub client_id: String,
    pub client_secret: String,
    pub scope: String,
}

impl std::fmt::Debug for Grant {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Grant")
    }
}

fn text(value: &Value, key: &str) -> String {
    let found = value.get(key).and_then(Value::as_str);
    found.unwrap_or("").to_string()
}

fn read(value: &Value) -> Grant {
    Grant {
        access: text(value, "access"),
        refresh: text(value, "refresh"),
        expires_ms: value
            .get("expires_ms")
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i64,
        token_url: text(value, "token_url"),
        client_id: text(value, "client_id"),
        client_secret: text(value, "client_secret"),
        scope: text(value, "scope"),
    }
}

fn written(grant: &Grant) -> Value {
    let string = |text: &str| Value::String(text.to_string());
    Value::Object(vec![
        ("access".to_string(), string(&grant.access)),
        ("refresh".to_string(), string(&grant.refresh)),
        (
            "expires_ms".to_string(),
            Value::Number(grant.expires_ms as f64),
        ),
        ("token_url".to_string(), string(&grant.token_url)),
        ("client_id".to_string(), string(&grant.client_id)),
        ("client_secret".to_string(), string(&grant.client_secret)),
        ("scope".to_string(), string(&grant.scope)),
    ])
}

pub fn of(vault: &dyn Vault, name: &str) -> Result<Option<Grant>, String> {
    Ok(vault.get(name)?.as_ref().map(read))
}

pub fn keep(vault: &dyn Vault, name: &str, grant: Option<&Grant>) -> Result<(), String> {
    vault.put(name, grant.map(written).as_ref())
}

pub fn stale(grant: &Grant, now_ms: i64) -> bool {
    ended(grant, now_ms) && !grant.refresh.is_empty()
}

pub fn ended(grant: &Grant, now_ms: i64) -> bool {
    grant.expires_ms != 0 && now_ms + EARLY_MS >= grant.expires_ms
}

pub fn tokens(body: &str, now_ms: i64, previous: &Grant) -> Result<Grant, String> {
    let answer = json::parse(body).map_err(|_| "the sign-in answer is not JSON".to_string())?;
    let access = text(&answer, "access_token");
    if access.is_empty() {
        let why = match text(&answer, "error_description") {
            empty if empty.is_empty() => text(&answer, "error"),
            described => described,
        };
        return Err(format!("the sign-in was refused: {why}"));
    }
    let seconds = answer.get("expires_in").and_then(Value::as_f64);
    let refresh = match text(&answer, "refresh_token") {
        empty if empty.is_empty() => previous.refresh.clone(),
        fresh => fresh,
    };
    Ok(Grant {
        access,
        refresh,
        expires_ms: seconds.map_or(0, |seconds| now_ms + seconds as i64 * 1000),
        ..previous.clone()
    })
}

pub fn renewed(http: &dyn Http, grant: &Grant, now_ms: i64) -> Result<Grant, String> {
    let mut pairs = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", grant.refresh.as_str()),
        ("client_id", grant.client_id.as_str()),
    ];
    if !grant.client_secret.is_empty() {
        pairs.push(("client_secret", grant.client_secret.as_str()));
    }
    let headers = [
        (
            "Content-Type".to_string(),
            "application/x-www-form-urlencoded".to_string(),
        ),
        ("Accept".to_string(), "application/json".to_string()),
    ];
    let reply = http.post(&grant.token_url, &headers, &form(&pairs))?;
    tokens(&reply.body, now_ms, grant)
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::{Rig, Shelf};

    fn grant() -> Grant {
        Grant {
            access: "old".to_string(),
            refresh: "again".to_string(),
            expires_ms: 5_000,
            token_url: "https://as.test/token".to_string(),
            client_id: "c1".to_string(),
            client_secret: String::new(),
            scope: "read".to_string(),
        }
    }

    #[test]
    fn a_grant_is_kept_by_connector_name_read_back_and_removed() {
        let vault = Shelf::default();
        assert_eq!(of(&vault, "docs"), Ok(None));
        keep(&vault, "docs", Some(&grant())).unwrap();
        keep(&vault, "wiki", Some(&Grant::default())).unwrap();
        assert_eq!(of(&vault, "docs"), Ok(Some(grant())));
        keep(&vault, "docs", None).unwrap();
        assert_eq!(of(&vault, "docs"), Ok(None));
        assert!(of(&vault, "wiki").unwrap().is_some());
        assert!(!format!("{:?}", grant()).contains("old"));
    }

    #[test]
    fn a_grant_near_its_end_is_renewed_and_keeps_the_refresh_token_when_none_comes_back() {
        assert!(stale(&grant(), 0) && !stale(&grant(), -100_000));
        assert!(!stale(&Grant::default(), 9_000_000));
        let rig = Rig::new().http_says(200, r#"{"access_token":"new","expires_in":3600}"#);
        let fresh = renewed(&rig.http, &grant(), 10_000).unwrap();
        assert_eq!(
            (fresh.access.as_str(), fresh.refresh.as_str()),
            ("new", "again")
        );
        assert_eq!(fresh.expires_ms, 3_610_000);
        let calls = rig.http.calls.lock().unwrap();
        assert_eq!(calls[0].0, "https://as.test/token");
        assert!(
            calls[0].2.contains("grant_type=refresh_token") && calls[0].2.contains("client_id=c1")
        );
    }

    #[test]
    fn a_refused_renewal_says_why() {
        let rig = Rig::new().http_says(400, r#"{"error":"invalid_grant"}"#);
        let error = renewed(&rig.http, &grant(), 0).unwrap_err();
        assert!(error.contains("invalid_grant"));
        assert!(tokens("<html>", 0, &grant()).is_err());
    }
}
