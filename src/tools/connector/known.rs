use super::veracode::Veracode;
use json::Value;
use sdk::Signer;
use std::sync::Arc;

const KNOWN: &str = include_str!("known.json");

pub fn known(key: &str) -> Vec<Value> {
    let parsed = json::parse(KNOWN).unwrap_or(Value::Null);
    let listed = parsed.get(key).and_then(Value::as_array);
    listed.map(<[Value]>::to_vec).unwrap_or_default()
}

pub fn signers() -> Vec<Arc<dyn Signer>> {
    vec![Arc::new(Veracode)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_known_services_and_watches_are_read_and_veracode_signs() {
        assert_eq!(known("connectors").len(), 7);
        assert_eq!(known("watches").len(), 1);
        assert!(known("nothing").is_empty());
        let schemes: Vec<String> = signers()
            .iter()
            .map(|each| each.scheme().to_string())
            .collect();
        assert_eq!(schemes, ["veracode"]);
    }
}
