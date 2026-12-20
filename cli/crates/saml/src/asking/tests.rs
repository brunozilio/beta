use super::{Places, stored};
use crate::spaces::{ASSERTION, METADATA, PROTOCOL};
use crate::xml;

const PLACES: Places = Places {
    entity: "https://a.b/api/sso/metadata?x&\"<",
    back: "https://a.b/api/sso/saml",
};

#[test]
fn the_question_names_the_server_and_where_to_answer() {
    let request = PLACES.request("https://id.b/sso?a=1&b=2", "_1", 0);
    let request = xml::read(&request, 10_000).unwrap();
    assert!(request.is(PROTOCOL, "AuthnRequest"));
    assert_eq!(request.attribute("ID"), Some("_1"));
    assert_eq!(
        request.attribute("Destination"),
        Some("https://id.b/sso?a=1&b=2")
    );
    assert_eq!(
        request.attribute("AssertionConsumerServiceURL"),
        Some(PLACES.back)
    );
    let issuer = request.only(ASSERTION, "Issuer").unwrap();
    assert_eq!(issuer.value(), Ok(PLACES.entity));
    let url = PLACES.asked("https://id.b/sso?a=1", ("_1", "s+1"), 0);
    assert!(url.starts_with("https://id.b/sso?a=1&SAMLRequest="));
    assert!(url.ends_with("&RelayState=s%2B1"));
}

#[test]
fn what_an_administrator_imports_names_the_same_places() {
    let root = xml::read(&PLACES.metadata(), 10_000).unwrap();
    assert_eq!(root.attribute("entityID"), Some(PLACES.entity));
    let role = root.only(METADATA, "SPSSODescriptor").unwrap();
    assert_eq!(role.attribute("WantAssertionsSigned"), Some("true"));
    let service = role.only(METADATA, "AssertionConsumerService").unwrap();
    assert_eq!(service.attribute("Location"), Some(PLACES.back));
}

#[test]
fn a_long_text_is_kept_in_several_blocks() {
    let long = vec![7u8; 70_000];
    let packed = stored(&long);
    assert_eq!(packed[..5], [0, 0xff, 0xff, 0, 0]);
    assert_eq!(packed[5 + 65_535], 1);
    assert_eq!(packed.len(), 70_010);
}
