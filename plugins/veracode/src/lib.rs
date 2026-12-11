mod veracode;

use plugin::guest::{Offer, catalogued};
use std::sync::Arc;

pub use veracode::Veracode;

const CATALOG: &str = include_str!("../catalog.json");

const WORDS: [(&str, &str); 5] = [
    ("portuguese", include_str!("../words/portuguese.tsv")),
    ("spanish", include_str!("../words/spanish.tsv")),
    ("french", include_str!("../words/french.tsv")),
    ("german", include_str!("../words/german.tsv")),
    ("italian", include_str!("../words/italian.tsv")),
];

pub fn offer() -> Result<Offer, String> {
    let mut offer = catalogued(CATALOG, &WORDS)?;
    offer.signers = vec![Arc::new(Veracode)];
    Ok(offer)
}

#[cfg(test)]
mod tests {
    use commands::views::connectors::catalog::preset;
    use json::Value;

    #[test]
    fn the_service_is_one_the_program_takes_and_signs_with_this_scheme() {
        let offer = super::offer().unwrap();
        assert_eq!(offer.connectors.len(), 1);
        let read = preset(&offer.connectors[0]).unwrap();
        assert_eq!(read.name, "veracode");
        assert_eq!(
            offer.connectors[0].get("scheme").and_then(Value::as_str),
            Some("veracode")
        );
        let schemes: Vec<&str> = offer.signers.iter().map(|each| each.scheme()).collect();
        assert_eq!(schemes, ["veracode"]);
        assert!(offer.watches.is_empty());
    }

    #[test]
    fn every_text_the_service_shows_is_translated_here_or_by_the_program() {
        let offer = super::offer().unwrap();
        for (language, files) in sys::words::catalogs() {
            let program: Vec<&str> = files
                .iter()
                .flat_map(|(_, text)| text.lines())
                .filter_map(|line| line.split('\t').next())
                .collect();
            let gaps = testkit::untranslated(&offer.connectors, &[], &offer.words, &program);
            assert!(gaps.is_empty(), "{language}: {gaps:?}");
        }
    }
}
