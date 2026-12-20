use crate::instant;
use crate::spaces::{ASSERTION, METADATA, POST, PROTOCOL};
use encoding::base64;

const STORED: usize = 0xffff;

fn quoted(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

fn stored(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut chunks = bytes.chunks(STORED).peekable();
    while let Some(chunk) = chunks.next() {
        let length = chunk.len() as u16;
        out.push(u8::from(chunks.peek().is_none()));
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&(!length).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    out
}

fn percent(text: &str) -> String {
    let each = |byte: u8| match byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
        true => char::from(byte).to_string(),
        false => format!("%{byte:02X}"),
    };
    text.bytes().map(each).collect()
}

pub struct Places<'a> {
    pub entity: &'a str,
    pub back: &'a str,
}

impl Places<'_> {
    pub fn request(&self, address: &str, id: &str, now: i64) -> String {
        format!(
            "<samlp:AuthnRequest xmlns:samlp=\"{PROTOCOL}\" xmlns:saml=\"{ASSERTION}\" ID=\"{}\" Version=\"2.0\" IssueInstant=\"{}\" Destination=\"{}\" AssertionConsumerServiceURL=\"{}\" ProtocolBinding=\"{POST}\"><saml:Issuer>{}</saml:Issuer></samlp:AuthnRequest>",
            quoted(id),
            instant::written(now),
            quoted(address),
            quoted(self.back),
            quoted(self.entity)
        )
    }

    pub fn asked(&self, address: &str, (id, state): (&str, &str), now: i64) -> String {
        let request = self.request(address, id, now);
        let packed = base64::encode(&stored(request.as_bytes()));
        let mark = if address.contains('?') { '&' } else { '?' };
        format!(
            "{address}{mark}SAMLRequest={}&RelayState={}",
            percent(&packed),
            percent(state)
        )
    }

    pub fn metadata(&self) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<md:EntityDescriptor xmlns:md=\"{METADATA}\" entityID=\"{}\"><md:SPSSODescriptor AuthnRequestsSigned=\"false\" WantAssertionsSigned=\"true\" protocolSupportEnumeration=\"{PROTOCOL}\"><md:AssertionConsumerService Binding=\"{POST}\" Location=\"{}\" index=\"0\" isDefault=\"true\"/></md:SPSSODescriptor></md:EntityDescriptor>\n",
            quoted(self.entity),
            quoted(self.back)
        )
    }
}

#[cfg(test)]
mod tests;
