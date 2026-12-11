#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Challenge {
    pub error: String,
    pub scope: Vec<String>,
    pub resource_metadata: String,
}

impl Challenge {
    pub fn wants_scope(&self) -> bool {
        self.error == "insufficient_scope" && !self.scope.is_empty()
    }
}

fn pairs(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(equals) = rest.find('=') {
        let key = rest[..equals].trim_matches([' ', ',']).to_ascii_lowercase();
        let after = &rest[equals + 1..];
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => {
                let end = quoted.find('"').unwrap_or(quoted.len());
                (&quoted[..end], quoted.get(end + 1..).unwrap_or(""))
            }
            None => {
                let end = after.find(',').unwrap_or(after.len());
                (after[..end].trim(), &after[end..])
            }
        };
        found.push((key, value.to_string()));
        rest = next;
    }
    found
}

pub fn read(headers: &[(String, String)]) -> Option<Challenge> {
    let named = |(name, _): &&(String, String)| name.eq_ignore_ascii_case("www-authenticate");
    let (_, value) = headers.iter().find(named)?;
    let (scheme, rest) = value.trim().split_once(' ').unwrap_or((value.trim(), ""));
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let mut challenge = Challenge::default();
    for (key, value) in pairs(rest) {
        match key.as_str() {
            "error" => challenge.error = value,
            "scope" => challenge.scope = value.split_whitespace().map(str::to_string).collect(),
            "resource_metadata" => challenge.resource_metadata = value,
            _ => {}
        }
    }
    Some(challenge)
}

pub fn union(kept: &[String], wanted: &[String]) -> Vec<String> {
    let mut all = kept.to_vec();
    for scope in wanted {
        if !all.contains(scope) {
            all.push(scope.clone());
        }
    }
    all
}

#[cfg(test)]
mod tests {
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
}
