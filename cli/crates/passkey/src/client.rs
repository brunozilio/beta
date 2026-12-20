use encoding::base64;
use json::Value;

pub struct Expected<'a> {
    pub challenge: &'a [u8],
    pub origin: &'a str,
    pub rp: &'a str,
}

pub fn checked(client: &[u8], kind: &str, expected: &Expected) -> Result<(), String> {
    let text = std::str::from_utf8(client).map_err(|_| "the browser sent unreadable text")?;
    let told = json::parse(text).map_err(|_| "the browser sent unreadable text")?;
    let field = |name: &str| told.get(name).and_then(Value::as_str).unwrap_or("");
    if field("type") != kind {
        return Err("the browser answered another question".to_string());
    }
    if field("challenge") != base64::encode_url(expected.challenge) {
        return Err("the answer is to an older question; try again".to_string());
    }
    if field("origin") != expected.origin {
        return Err("the passkey was used on another address".to_string());
    }
    let alone = matches!(told.get("crossOrigin"), None | Some(Value::Bool(false)));
    if !alone || told.get("topOrigin").is_some() {
        return Err("the passkey was used from inside another page".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
