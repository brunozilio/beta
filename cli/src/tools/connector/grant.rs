use json::Value;
use providers::support::oauth::form;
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

pub fn renew(vault: &dyn Vault, name: &str, grant: &Grant) -> Result<(), String> {
    vault.renew(name, &written(grant))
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
mod tests;
