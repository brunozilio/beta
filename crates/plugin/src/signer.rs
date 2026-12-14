use crate::codec::{Fields, get};
use crate::peer::{Answer, Fault, Peer};
use json::Value;
use signing::{Signer, Signing};
use std::sync::Arc;

pub const SIGN: &str = "sign";

pub struct Remote {
    peer: Arc<Peer>,
    scheme: String,
}

impl Remote {
    pub fn new(peer: Arc<Peer>, scheme: String) -> Remote {
        Remote { peer, scheme }
    }
}

fn asked(scheme: &str, signing: &Signing) -> Value {
    Fields::new()
        .with("scheme", &scheme.to_string())
        .with("method", &signing.method.to_string())
        .with("url", &signing.url.to_string())
        .with("user", &signing.user.to_string())
        .with("secret", &signing.secret.to_string())
        .value("now_ms", Value::Number(signing.now_ms as f64))
        .with("nonce", &signing.nonce.to_string())
        .done()
}

impl Signer for Remote {
    fn scheme(&self) -> &str {
        &self.scheme
    }

    fn sign(&self, signing: &Signing) -> Result<String, String> {
        let refuse = |method: &str, _: &Value| {
            Err(Fault::from(format!(
                "the program lends no {method} to a signature"
            )))
        };
        let answer = self
            .peer
            .call(SIGN, asked(&self.scheme, signing), None, &refuse)?;
        answer.as_str().map(str::to_string).ok_or_else(|| {
            format!(
                "the plugin {} signed with something other than text",
                self.peer.name()
            )
        })
    }
}

pub fn signed(signers: &[Arc<dyn Signer>], params: &Value) -> Answer {
    let text = |name: &str| -> Result<String, Fault> { Ok(get::<String>(params, name)?) };
    let scheme = text("scheme")?;
    let signer = signers
        .iter()
        .find(|each| each.scheme() == scheme)
        .ok_or_else(|| Fault::from(format!("this plugin signs no {scheme} requests")))?;
    let now: f64 = get(params, "now_ms")?;
    let (method, url, user, secret, nonce) = (
        text("method")?,
        text("url")?,
        text("user")?,
        text("secret")?,
        text("nonce")?,
    );
    let signing = Signing {
        method: &method,
        url: &url,
        user: &user,
        secret: &secret,
        now_ms: now as i64,
        nonce: &nonce,
    };
    let header = signer.sign(&signing).map_err(Fault::from)?;
    Ok(Value::String(header))
}
