use super::Canonical;
use crate::xml;
use encoding::base64;

const FORMS: &str = include_str!("forms.txt");

fn text(encoded: &str) -> String {
    String::from_utf8(base64::decode(encoded).unwrap()).unwrap()
}

#[test]
fn each_document_is_written_as_another_implementation_writes_it() {
    for line in FORMS.lines() {
        let [given, inclusive, wanted] = line.split(' ').collect::<Vec<_>>()[..] else {
            panic!("{line}");
        };
        let prefixes = inclusive.split(',').filter(|prefix| *prefix != "-");
        let canonical = Canonical {
            without: None,
            inclusive: prefixes.map(str::to_string).collect(),
        };
        let root = xml::read(&text(given), 10_000).unwrap();
        assert_eq!(canonical.written(&root), text(wanted), "{}", text(given));
    }
}
