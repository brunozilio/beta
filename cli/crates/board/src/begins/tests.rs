use super::{Kind, Work};

#[test]
fn work_that_waits_is_read_back_as_it_was() {
    for kind in [Kind::Start, Kind::Say, Kind::Build] {
        let work = Work {
            kind,
            text: "go on".to_string(),
            images: vec!["a.png".to_string()],
            item: "i-1".to_string(),
            said: true,
            after: 7,
            fix: "f-1".to_string(),
        };
        assert_eq!(Work::read(&work.value()), work);
    }
}
