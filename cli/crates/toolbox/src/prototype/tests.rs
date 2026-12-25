use super::*;

const GIVEN: &str = r#"{"switch":"prototype_1a2b3c4d","width":1280,"height":800,"decisions":[{"name":"List","options":[{"name":"Table"},{"name":"By day"}]},{"name":"Filtro da lista","options":[{"name":"Tabs"},{"name":"Search"}],"picked":"Search"}],"shots":["0.png","1.png","2.png","3.png"],"patch":"changes.diff"}"#;

fn shown(text: &str) -> Result<Shown, String> {
    Shown::read(&json::parse(text).unwrap())
}

#[test]
fn every_mix_has_its_place_and_its_address() {
    let shown = shown(GIVEN).unwrap();
    let mixes = mixes(&shown.decisions);
    assert_eq!(mixes, [[0, 0], [0, 1], [1, 0], [1, 1]]);
    assert_eq!(shown.shot(&[1, 0]), Some("2.png"));
    assert_eq!(shown.shot(&[1, 2]), None);
    let first = address(&shown.decisions, &[1, 0]);
    assert_eq!(first, "List:1,Filtro da lista:1");
    let said = told(&shown.decisions, &[1, 0]);
    assert_eq!(said, "List: By day, Filtro da lista: Search");
}

#[test]
fn a_picked_option_goes_first_and_keeps_its_place_in_the_address() {
    let first = shown(GIVEN).unwrap();
    let filter = &first.decisions[1];
    let ways: Vec<(&str, usize)> = filter
        .options
        .iter()
        .map(|way| (&*way.name, way.at))
        .collect();
    assert_eq!(ways, [("Search", 1), ("Tabs", 0)]);
    assert!(!filter.open() && first.decisions[0].open());
    assert_eq!(shown(&first.value().to_json()).unwrap(), first);
}

#[test]
fn the_switch_joins_the_address_before_its_fragment() {
    let with = |path: &str| opened(path, ("p_1", "Ação:0,B:1"));
    assert_eq!(with("/"), "/?p_1=A%C3%A7%C3%A3o:0,B:1");
    assert_eq!(with("/a?b=c#/d?e"), "/a?b=c&p_1=A%C3%A7%C3%A3o:0,B:1#/d?e");
}

#[test]
fn what_does_not_hold_together_is_refused() {
    for (from, to) in [
        (r#""3.png""#, r#""../3.png""#),
        (r#","3.png""#, ""),
        (r#""changes.diff""#, r#""""#),
        (r#""picked":"Search""#, r#""picked":"Bar""#),
        ("By day", "By, day"),
        ("By day", "Table"),
        (r#""width":1280"#, r#""width":9"#),
        (r#"{"name":"Tabs"}"#, r#"{"name":"Tabs","at":7}"#),
    ] {
        assert!(shown(&GIVEN.replace(from, to)).is_err(), "{to}");
    }
    let four: Vec<String> = ["A", "B", "C", "D"]
        .map(|name| format!(r#"{{"name":"{name}","options":[{{"name":"x"}}]}}"#))
        .to_vec();
    let four = format!(r#"{{"decisions":[{}]}}"#, four.join(","));
    assert!(decisions(&json::parse(&four).unwrap()).is_err());
}
