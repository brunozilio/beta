use super::field;
use encoding::hmac::hmac_sha256;
use json::Value;

const VERACODE: &str = "VERACODE-HMAC-SHA-256";
const VERACODE_VERSION: &str = "vcode_request_version_1";

#[derive(Clone, PartialEq, Eq)]
pub struct Keys {
    id: String,
    key: Vec<u8>,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Keys")
    }
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text
        .chars()
        .map(|each| each.to_digit(16).map(|digit| digit as u8))
        .collect();
    let digits = digits.filter(|digits| digits.len() % 2 == 0)?;
    Some(
        digits
            .chunks(2)
            .map(|pair| pair[0] * 16 + pair[1])
            .collect(),
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unprefixed(text: &str) -> &str {
    text.split_once('-').map_or(text, |(_, rest)| rest)
}

pub fn keys(
    value: &Value,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<Keys>, String> {
    if field(value, "scheme") != "veracode" {
        return Ok(None);
    }
    let read = |key: &str| {
        let name = field(value, key);
        let found = variable(name).filter(|found| !found.is_empty());
        found.ok_or_else(|| format!("the {name} variable is not set; set it and start again"))
    };
    let (id, key) = (read("user")?, read("token")?);
    let key = unhex(unprefixed(key.trim())).ok_or_else(|| {
        format!(
            "the {} variable is not a Veracode API key; copy it again",
            field(value, "token")
        )
    })?;
    Ok(Some(Keys {
        id: unprefixed(id.trim()).to_string(),
        key,
    }))
}

pub fn veracode(keys: &Keys, method: &str, url: &str, millis: i64, nonce: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let (host, path) = rest.split_at(rest.find('/')?);
    let data = format!(
        "id={}&host={}&url={path}&method={method}",
        keys.id.to_lowercase(),
        host.to_lowercase()
    );
    let by_nonce = hmac_sha256(&keys.key, &unhex(nonce)?);
    let by_date = hmac_sha256(&by_nonce, millis.to_string().as_bytes());
    let by_version = hmac_sha256(&by_date, VERACODE_VERSION.as_bytes());
    let signature = hex(&hmac_sha256(&by_version, data.as_bytes()));
    Some(format!(
        "{VERACODE} id={},ts={millis},nonce={nonce},sig={signature}",
        keys.id
    ))
}
#[cfg(test)]
mod tests {
    use crate::tools::connector::testing::signed_tools;
    use crate::tools::connector::{config::load, testing::SIGNED, testing::more};
    use crate::tools::testing::{Rig, args};

    #[test]
    fn a_veracode_call_is_signed_with_the_key_chain_and_the_keys_never_show() {
        let rig = Rig::new().http_says(200, "{}");
        let input =
            args(r#"{"service":"veracode","path":"/appsec/v1/applications?page=0&size=100"}"#);
        signed_tools()[0].run(&rig.ctx(), &input).unwrap();
        let calls = rig.http.calls.lock().unwrap();
        let expected = "VERACODE-HMAC-SHA-256 id=3ddaeeb10ca690df3fee5e3bd1c329fa,ts=1700000000123,nonce=000102030405060708090a0b0c0d0e0f,sig=70efdd004ee88f27c06d7e38b108c0b1a71f2629a76a2976751bf85d142e4ad3";
        assert!(
            calls[0]
                .1
                .contains(&("Authorization".into(), expected.into()))
        );
        let services = load(&Rig::new().with_file("/c", SIGNED).files, "/c", &more).unwrap();
        assert!(!format!("{:?}", services[0].keys).contains("0123"));
    }
}
