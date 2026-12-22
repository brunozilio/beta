use super::{of, setting};
use crate::card::Card;
use crate::value::string;

fn speaking(code: &str) -> Option<String> {
    setting(&Card::blank("c", vec![("language", string(code))]))
}

#[test]
fn the_language_a_person_reads_the_board_in_goes_to_the_agent_by_its_name() {
    assert_eq!(of("language=pt-BR&x=1"), Some("pt"));
    assert_eq!(of("language=en-US"), Some("en"));
    assert_eq!((of("language=zz"), of("")), (None, None));
    assert_eq!(speaking("pt").as_deref(), Some("language=Portuguese"));
    assert_eq!(speaking("de").as_deref(), Some("language=German"));
    assert_eq!(speaking("en").as_deref(), Some("language=default"));
    assert_eq!((speaking(""), speaking("zz")), (None, None));
}
