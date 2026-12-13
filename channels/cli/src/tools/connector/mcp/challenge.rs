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
mod tests;
