use json::Value;

const KNOWN: &str = include_str!("known.json");

pub fn known(key: &str) -> Vec<Value> {
    let parsed = json::parse(KNOWN).unwrap_or(Value::Null);
    let listed = parsed.get(key).and_then(Value::as_array);
    listed.map(<[Value]>::to_vec).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_known_services_and_watches_are_read() {
        assert_eq!(known("connectors").len(), 6);
        assert_eq!(known("watches").len(), 1);
        assert!(known("nothing").is_empty());
    }
}
