use encoding::hmac::hmac_sha256;
use sdk::{Signer, Signing};

const SCHEME: &str = "veracode";
const VERACODE: &str = "VERACODE-HMAC-SHA-256";
const VERSION: &str = "vcode_request_version_1";

pub struct Veracode;

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text
        .chars()
        .map(|each| each.to_digit(16).map(|digit| digit as u8))
        .collect();
    let digits = digits.filter(|digits| !digits.is_empty() && digits.len() % 2 == 0)?;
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
    let text = text.trim();
    text.split_once('-').map_or(text, |(_, rest)| rest)
}

fn place(url: &str) -> Option<(&str, &str)> {
    let rest = url.split_once("://")?.1;
    Some(rest.split_at(rest.find('/')?))
}

impl Signer for Veracode {
    fn scheme(&self) -> &str {
        SCHEME
    }

    fn sign(&self, signing: &Signing) -> Result<String, String> {
        let id = unprefixed(signing.user);
        let key = unhex(unprefixed(signing.secret)).ok_or(
            "that is not a Veracode API key; copy it again from the Veracode API credentials",
        )?;
        let nonce = unhex(signing.nonce).ok_or("the nonce to sign with is not hexadecimal")?;
        let (host, path) = place(signing.url).ok_or("the address to sign has no path")?;
        let data = format!(
            "id={}&host={}&url={path}&method={}",
            id.to_lowercase(),
            host.to_lowercase(),
            signing.method
        );
        let by_nonce = hmac_sha256(&key, &nonce);
        let by_date = hmac_sha256(&by_nonce, signing.now_ms.to_string().as_bytes());
        let by_version = hmac_sha256(&by_date, VERSION.as_bytes());
        let signature = hex(&hmac_sha256(&by_version, data.as_bytes()));
        Ok(format!(
            "{VERACODE} id={id},ts={},nonce={},sig={signature}",
            signing.now_ms, signing.nonce
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::Veracode;
    use sdk::{Signer, Signing};

    fn signing(secret: &str) -> Signing<'_> {
        Signing {
            method: "GET",
            url: "https://api.veracode.com/appsec/v1/applications?page=0&size=100",
            user: "vera01ei-3ddaeeb10ca690df3fee5e3bd1c329fa",
            secret,
            now_ms: 1_700_000_000_123,
            nonce: "000102030405060708090a0b0c0d0e0f",
        }
    }

    #[test]
    fn a_call_is_signed_with_the_key_chain_as_veracode_asks() {
        let expected = "VERACODE-HMAC-SHA-256 id=3ddaeeb10ca690df3fee5e3bd1c329fa,ts=1700000000123,nonce=000102030405060708090a0b0c0d0e0f,sig=70efdd004ee88f27c06d7e38b108c0b1a71f2629a76a2976751bf85d142e4ad3";
        let key = format!("vera01es-{}", "0123456789abcdef".repeat(8));
        assert_eq!(Veracode.sign(&signing(&key)), Ok(expected.to_string()));
        assert_eq!(Veracode.scheme(), "veracode");
    }

    #[test]
    fn a_key_that_is_not_hexadecimal_is_refused_without_showing_it() {
        let refused = Veracode.sign(&signing("vera01es-not-a-key")).unwrap_err();
        assert!(refused.contains("not a Veracode API key") && !refused.contains("not-a-key"));
        assert!(Veracode.sign(&signing("")).is_err());
    }
}
