use crate::canonical::{Canonical, EXCLUSIVE};
use crate::spaces::{ASSERTION, PROTOCOL};
use crate::xml::Element;
use encoding::base64;
use encoding::rsa::PublicKey;
use encoding::sha256::sha256;
use std::collections::BTreeSet;

pub const DSIG: &str = "http://www.w3.org/2000/09/xmldsig#";
const ENVELOPED: &str = "http://www.w3.org/2000/09/xmldsig#enveloped-signature";
const RSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256";
const SHA256: &str = "http://www.w3.org/2001/04/xmlenc#sha256";
const IDS: [&str; 3] = ["ID", "Id", "id"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Key,
    Why(String),
}

impl From<String> for Refused {
    fn from(why: String) -> Refused {
        Refused::Why(why)
    }
}

impl From<&str> for Refused {
    fn from(why: &str) -> Refused {
        Refused::Why(why.to_string())
    }
}

pub fn assertion<'a>(root: &'a Element, keys: &[PublicKey]) -> Result<&'a Element, Refused> {
    if !root.is(PROTOCOL, "Response") {
        return Err("it is not a SAML response".into());
    }
    let mut all = Vec::new();
    root.everything(&mut all);
    let count = |local: &str| all.iter().filter(|each| each.name.local == local).count();
    if count("EncryptedAssertion") + count("EncryptedID") + count("EncryptedData") > 0 {
        return Err(
            "it is encrypted; turn assertion encryption off for this application in the identity provider"
                .into(),
        );
    }
    if count("Assertion") != 1 || count("Response") != 1 {
        return Err("it must hold one response with one assertion".into());
    }
    let assertion = root.only(ASSERTION, "Assertion")?;
    once(&all)?;
    let signed: Vec<(&Element, &Element)> = [root, assertion]
        .into_iter()
        .flat_map(|each| each.named(DSIG, "Signature").map(move |mark| (each, mark)))
        .collect();
    if signed.is_empty() {
        return Err("neither the response nor its assertion is signed".into());
    }
    if count("Signature") != signed.len() || (signed.len() > 1 && twice(&signed)) {
        return Err("it has a signature where none is due".into());
    }
    for (covered, mark) in signed {
        verified(covered, mark, keys)?;
    }
    Ok(assertion)
}

fn twice(signed: &[(&Element, &Element)]) -> bool {
    signed
        .windows(2)
        .any(|pair| std::ptr::eq(pair[0].0, pair[1].0))
}

fn once(all: &[&Element]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    let named = all.iter().flat_map(|each| &each.attributes);
    for each in named.filter(|each| IDS.contains(&each.name.local.as_str())) {
        if !seen.insert(each.value.as_str()) {
            return Err("two of its elements have the same id".to_string());
        }
    }
    Ok(())
}

fn algorithm<'a>(element: &'a Element, what: &str) -> Result<&'a str, String> {
    let found = element.attribute("Algorithm");
    found.ok_or_else(|| format!("its signature names no {what}"))
}

fn inclusive(method: &Element) -> Result<BTreeSet<String>, String> {
    let mut inside = method.elements();
    let Some(list) = inside.next() else {
        return Ok(BTreeSet::new());
    };
    if !list.is(EXCLUSIVE, "InclusiveNamespaces") || inside.next().is_some() {
        return Err("its signature asks for something this server does not do".to_string());
    }
    let prefixes = list.attribute("PrefixList").unwrap_or_default();
    let prefix = |each: &str| match each {
        "#default" => String::new(),
        each => each.to_string(),
    };
    Ok(prefixes.split_whitespace().map(prefix).collect())
}

fn decoded(element: &Element) -> Result<Vec<u8>, String> {
    let text: String = element.value()?.split_whitespace().collect();
    base64::decode(&text).map_err(|_| format!("its {} is not base64", element.name.local))
}

fn exclusive(method: &Element) -> Result<BTreeSet<String>, String> {
    match algorithm(method, "canonical form")? {
        EXCLUSIVE => inclusive(method),
        other => Err(format!(
            "its signature uses {other}; only {EXCLUSIVE} is taken"
        )),
    }
}

fn verified(covered: &Element, mark: &Element, keys: &[PublicKey]) -> Result<(), Refused> {
    let info = mark.only(DSIG, "SignedInfo")?;
    let method = info.only(DSIG, "SignatureMethod")?;
    match algorithm(method, "method")? {
        RSA_SHA256 => {}
        other => {
            return Err(Refused::Why(format!(
                "it is signed with {other}; choose RSA with SHA-256 in the identity provider"
            )));
        }
    }
    let canonical = Canonical {
        without: None,
        inclusive: exclusive(info.only(DSIG, "CanonicalizationMethod")?)?,
    };
    let signature = decoded(mark.only(DSIG, "SignatureValue")?)?;
    let message = canonical.written(info);
    let opens = |key: &PublicKey| key.signed_sha256(message.as_bytes(), &signature);
    if !keys.iter().any(opens) {
        return Err(Refused::Key);
    }
    digested(covered, mark, info.only(DSIG, "Reference")?)
}

fn digested(covered: &Element, mark: &Element, reference: &Element) -> Result<(), Refused> {
    let id = covered.attribute("ID").filter(|id| !id.is_empty());
    let id = id.ok_or("what it signs has no id")?;
    let uri = reference.attribute("URI").unwrap_or_default();
    if uri.strip_prefix('#') != Some(id) {
        return Err("its signature is for something else".into());
    }
    let transforms = reference.only(DSIG, "Transforms")?;
    let steps: Vec<&Element> = transforms.elements().collect();
    let [first, second] = steps.as_slice() else {
        return Err("its signature changes what it signs in an unknown way".into());
    };
    if algorithm(first, "transform")? != ENVELOPED || first.elements().next().is_some() {
        return Err("its signature changes what it signs in an unknown way".into());
    }
    let canonical = Canonical {
        without: Some(mark),
        inclusive: exclusive(second)?,
    };
    match algorithm(reference.only(DSIG, "DigestMethod")?, "digest")? {
        SHA256 => {}
        other => {
            return Err(Refused::Why(format!(
                "its digest uses {other}; choose SHA-256 in the identity provider"
            )));
        }
    }
    let expected = decoded(reference.only(DSIG, "DigestValue")?)?;
    match sha256(canonical.written(covered).as_bytes())[..] == expected[..] {
        true => Ok(()),
        false => Err("what it signs was changed".into()),
    }
}
