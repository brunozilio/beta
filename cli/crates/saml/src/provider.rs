use crate::certificate::key;
use crate::instant;
use crate::signature::DSIG;
use crate::spaces::{METADATA, PROTOCOL, REDIRECT};
use crate::xml::{self, Element};
use encoding::base64;
use encoding::rsa::PublicKey;

const LARGEST: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provider {
    pub entity: String,
    pub address: String,
    pub keys: Vec<PublicKey>,
}

fn described<'a>(root: &'a Element, found: &mut Vec<(&'a Element, &'a Element)>) {
    if root.is(METADATA, "EntityDescriptor") {
        let role = root.named(METADATA, "IDPSSODescriptor");
        found.extend(role.map(|role| (root, role)));
        return;
    }
    if root.is(METADATA, "EntitiesDescriptor") {
        for each in root.elements() {
            described(each, found);
        }
    }
}

fn signing(role: &Element) -> Result<Vec<PublicKey>, String> {
    let mut all = Vec::new();
    let signs = |each: &&Element| !matches!(each.attribute("use"), Some("encryption"));
    for each in role.named(METADATA, "KeyDescriptor").filter(signs) {
        each.everything(&mut all);
    }
    let certificates = all.iter().filter(|each| each.is(DSIG, "X509Certificate"));
    let mut keys = Vec::new();
    let mut problem = "it has no signing certificate".to_string();
    for each in certificates {
        let text: String = each.value()?.split_whitespace().collect();
        match base64::decode(&text).and_then(|bytes| key(&bytes)) {
            Ok(key) => keys.push(key),
            Err(why) => problem = why,
        }
    }
    match keys.is_empty() {
        true => Err(problem),
        false => Ok(keys),
    }
}

fn current(element: &Element, now: i64) -> bool {
    let until = element.attribute("validUntil").map(instant::read);
    until.is_none_or(|until| until.is_some_and(|until| until > now))
}

impl Provider {
    pub fn read(text: &str, now: i64) -> Result<Provider, String> {
        let root = xml::read(text, LARGEST)?;
        let mut found = Vec::new();
        described(&root, &mut found);
        let [(entity, role)] = found.as_slice() else {
            return Err("it must describe one identity provider".to_string());
        };
        if ![&root, entity, role].iter().all(|each| current(each, now)) {
            return Err("its validity has ended".to_string());
        }
        let speaks = role.attribute("protocolSupportEnumeration");
        if !speaks.is_some_and(|all| all.split_whitespace().any(|each| each == PROTOCOL)) {
            return Err("it does not speak SAML 2.0".to_string());
        }
        let mut services = role.named(METADATA, "SingleSignOnService");
        let service = services.find(|each| each.attribute("Binding") == Some(REDIRECT));
        let address = service.and_then(|each| each.attribute("Location"));
        let address = address.filter(|address| sso::safe(address) && plain(address));
        let entity = entity.attribute("entityID").unwrap_or_default();
        if entity.is_empty() {
            return Err("it has no entityID".to_string());
        }
        Ok(Provider {
            entity: entity.to_string(),
            address: address
                .ok_or("it names no https:// address to sign in by redirect")?
                .to_string(),
            keys: signing(role)?,
        })
    }
}

fn plain(address: &str) -> bool {
    address.bytes().all(|byte| byte.is_ascii_graphic()) && !address.contains('#')
}
