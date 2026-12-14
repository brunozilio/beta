use super::*;
use crate::tools::repo_map::declarations::extract;

fn source(path: &str, text: &str) -> Source {
    Source {
        path: path.to_string(),
        declarations: extract(path, text),
        text: text.to_string(),
    }
}

fn sources() -> Vec<Source> {
    vec![
        source(
            "app/b.py",
            "from c import helper\ndef run():\n    helper()\n",
        ),
        source("app/c.py", "def helper():\n    pass\n"),
        source("app/d.py", "def other():\n    helper()\n"),
    ]
}

fn paths(sources: &[Source], ranking: &Ranking) -> Vec<String> {
    ranking
        .order
        .iter()
        .map(|index| sources[*index].path.clone())
        .collect()
}

#[test]
fn the_file_the_others_refer_to_ranks_first() {
    let sources = sources();
    let ranking = rank(&sources, &[]);
    assert_eq!(
        paths(&sources, &ranking),
        vec!["app/c.py", "app/b.py", "app/d.py"]
    );
    assert!(!ranking.focused);
}

#[test]
fn a_focus_on_a_path_or_a_name_ranks_around_it() {
    let sources = sources();
    let by_path = rank(&sources, &["d.py".to_string()]);
    assert_eq!(paths(&sources, &by_path)[0], "app/d.py");
    assert!(by_path.focused);
    let by_name = rank(&sources, &["run".to_string()]);
    assert_eq!(paths(&sources, &by_name)[0], "app/b.py");
}

#[test]
fn a_focus_that_matches_nothing_ranks_as_without_one() {
    let sources = sources();
    let ranking = rank(&sources, &["nowhere".to_string()]);
    assert!(!ranking.focused);
    assert_eq!(paths(&sources, &ranking)[0], "app/c.py");
}

#[test]
fn a_long_compound_name_weighs_more_than_a_short_common_word() {
    assert!(importance("OrderService", 1) > importance("text", 1));
    assert!(importance("order_service", 1) > importance("order", 1));
    assert!(importance("run", 6) < importance("run", 1));
}

#[test]
fn a_file_mentioning_its_own_names_gains_nothing() {
    let sources = vec![
        source("a.py", "def alone():\n    alone()\n    alone()\n"),
        source("b.py", "def busy():\n    pass\n"),
    ];
    let ranking = rank(&sources, &[]);
    assert_eq!(paths(&sources, &ranking), vec!["a.py", "b.py"]);
}
