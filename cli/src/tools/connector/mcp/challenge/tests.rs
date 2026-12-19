use super::*;

fn header(value: &str) -> Vec<(String, String)> {
    vec![("WWW-Authenticate".to_string(), value.to_string())]
}

#[test]
fn a_bearer_challenge_names_its_metadata_its_scopes_and_its_error() {
    let challenge = read(&header(
            r#"Bearer error="insufficient_scope", scope="files:read files:write", resource_metadata="https://mcp.test/.well-known/oauth-protected-resource", error_description="File write, needed""#,
        ))
        .unwrap();
    assert_eq!(challenge.scope, ["files:read", "files:write"]);
    assert_eq!(
        challenge.resource_metadata,
        "https://mcp.test/.well-known/oauth-protected-resource"
    );
    assert!(challenge.wants_scope());
    let plain = read(&header("Bearer realm=mcp, scope=read")).unwrap();
    assert_eq!(plain.scope, ["read"]);
    assert!(!plain.wants_scope());
    assert!(read(&header(r#"Basic realm="x""#)).is_none());
    assert!(read(&[]).is_none());
}

#[test]
fn scopes_asked_again_are_added_once_to_the_ones_kept() {
    let kept = ["read".to_string()];
    let wanted = ["read".to_string(), "write".to_string()];
    assert_eq!(union(&kept, &wanted), ["read", "write"]);
}
