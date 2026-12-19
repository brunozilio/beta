use encoding::base64;
use json::Value;

const SKEW: f64 = 120.0;

pub struct Expected<'a> {
    pub issuer: &'a str,
    pub client: &'a str,
    pub nonce: &'a str,
    pub now: f64,
}

fn payload(token: &str) -> Option<Value> {
    let mut parts = token.split('.');
    let (_, body, _) = (parts.next()?, parts.next()?, parts.next()?);
    let bytes = base64::decode(body).ok()?;
    json::parse(&String::from_utf8(bytes).ok()?).ok()
}

fn meant_for(claims: &Value, client: &str) -> bool {
    let text = |name: &str| claims.get(name).and_then(Value::as_str);
    let listed = claims.get("aud").and_then(Value::as_array);
    match (text("aud"), listed) {
        (Some(only), _) => only == client,
        (None, Some(list)) => {
            let named = list.iter().any(|each| each.as_str() == Some(client));
            named && (list.len() == 1 || text("azp") == Some(client))
        }
        _ => false,
    }
}

pub fn claims(token: &str, expected: &Expected) -> Result<Value, String> {
    let refused = |what: &str| format!("the identity provider's answer was refused: {what}");
    let claims = payload(token).ok_or_else(|| refused("its token cannot be read"))?;
    let text = |name: &str| claims.get(name).and_then(Value::as_str).unwrap_or_default();
    let time = |name: &str| claims.get(name).and_then(Value::as_f64);
    if text("iss").trim_end_matches('/') != expected.issuer {
        return Err(refused("it comes from another issuer"));
    }
    if !meant_for(&claims, expected.client) {
        return Err(refused("it is meant for another application"));
    }
    if expected.nonce.is_empty() || text("nonce") != expected.nonce {
        return Err(refused("it answers another sign-in"));
    }
    if time("exp").is_none_or(|end| end + SKEW < expected.now) {
        return Err(refused("it has expired"));
    }
    if time("nbf").is_some_and(|start| start > expected.now + SKEW) {
        return Err(refused(
            "it is not valid yet; check the clock of this server",
        ));
    }
    if text("sub").is_empty() {
        return Err(refused("it names nobody"));
    }
    Ok(claims)
}

#[cfg(test)]
mod tests;
