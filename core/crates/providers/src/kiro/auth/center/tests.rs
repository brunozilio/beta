use super::{Center, center, checked};

fn anywhere(start_url: &str) -> bool {
    center(start_url) == Some(Center::Anywhere)
}

fn within(start_url: &str) -> Option<String> {
    match center(start_url) {
        Some(Center::In(region)) => Some(region),
        _ => None,
    }
}

#[test]
fn the_documented_access_portal_addresses_are_identity_centers() {
    for start_url in [
        "https://d-12345678.awsapps.com/start",
        "https://mycompany.awsapps.com/start",
        "https://mycompany.awsapps.com/start/#/",
        "https://view.awsapps.com/start",
        "https://start.us-gov-home.awsapps.com/directory/d-12345678",
        "https://identitycenter.amazonaws.com/ssoins-111111h2222j33pp",
    ] {
        assert!(anywhere(start_url), "{start_url}");
    }
    assert_eq!(
        within("https://ssoins-111111h2222j33pp.eu-west-1.portal.amazonaws.com").as_deref(),
        Some("eu-west-1")
    );
    assert_eq!(
        within("https://ssoins-111111h2222j33pp.portal.eu-west-1.app.aws").as_deref(),
        Some("eu-west-1")
    );
    assert_eq!(
        within("https://start.us-gov-west-1.us-gov-home.awsapps.com/directory/d-12345678")
            .as_deref(),
        Some("us-gov-west-1")
    );
}

#[test]
fn an_address_the_documentation_does_not_name_is_not_an_identity_center() {
    for start_url in [
        "https://attacker.example/start",
        "https://awsapps.com/start",
        "https://awsapps.com.attacker.example/start",
        "https://mycompany.awsapps.com@attacker.example/start",
        "https://mycompany.awsapps.com:8443/start",
        "https://MYCOMPANY.awsapps.com./start",
        "https://a.b.awsapps.com/start",
        "https://start.home.awsapps.cn/directory/d-12345678",
        "https://anything.app.aws",
        "https://mycompany.portal.eu-west-1.app.aws",
        "https://ssoins-111111h2222j33pp.portal.evil.app.aws",
        "https://ssoins-111111h2222j33pp.eu-west-1.console.amazonaws.com",
        "https://evil.identitycenter.amazonaws.com/ssoins-111111h2222j33pp",
        "https://identitycenter.amazonaws.com/other",
        "http://mycompany.awsapps.com/start",
        "https://mycompany.awsapps.com/start\n",
    ] {
        assert_eq!(center(start_url), None, "{start_url}");
    }
}

#[test]
fn a_start_url_that_names_its_region_is_followed_only_in_that_region() {
    let regional = "https://ssoins-111111h2222j33pp.portal.eu-west-1.app.aws";
    assert_eq!(checked(regional, "eu-west-1", false), Ok(()));
    let said = checked(regional, "us-east-1", false).unwrap_err();
    assert!(
        said.contains("belongs to the AWS region eu-west-1, not us-east-1"),
        "{said}"
    );
    assert_eq!(
        checked("https://mycompany.awsapps.com/start", "us-east-1", false),
        Ok(())
    );
}
