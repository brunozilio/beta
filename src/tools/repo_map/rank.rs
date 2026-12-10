use super::Source;
use std::collections::BTreeMap;

const DAMPING: f64 = 0.85;
const ITERATIONS: usize = 40;
const COMMON: usize = 5;
const COMMON_WEIGHT: f64 = 0.1;
const SPECIFIC_LENGTH: usize = 8;
const SPECIFIC_WEIGHT: f64 = 10.0;

type Edges = Vec<Vec<(usize, f64)>>;

pub struct Ranking {
    pub order: Vec<usize>,
    pub focused: bool,
}

pub fn rank(sources: &[Source], focus: &[String]) -> Ranking {
    let edges = graph(sources);
    let (start, focused) = personal(sources, focus);
    let scores = pagerank(&edges, &start);
    let mut order: Vec<usize> = (0..sources.len()).collect();
    order.sort_by(|a, b| {
        scores[*b]
            .total_cmp(&scores[*a])
            .then_with(|| sources[*a].path.cmp(&sources[*b].path))
    });
    Ranking { order, focused }
}

fn definers(sources: &[Source]) -> BTreeMap<&str, Vec<usize>> {
    let mut found: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, source) in sources.iter().enumerate() {
        for name in source
            .declarations
            .iter()
            .filter_map(|found| found.name.as_deref())
        {
            let owners = found.entry(name).or_default();
            if owners.last() != Some(&index) {
                owners.push(index);
            }
        }
    }
    found
}

fn identifiers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .filter(|word| word.chars().next().is_some_and(|c| !c.is_ascii_digit()))
}

fn importance(name: &str, owners: usize) -> f64 {
    let compound = name.contains('_')
        || (name.chars().any(char::is_uppercase) && name.chars().any(char::is_lowercase));
    let specific = if compound && name.len() >= SPECIFIC_LENGTH {
        SPECIFIC_WEIGHT
    } else {
        1.0
    };
    let common = if owners > COMMON { COMMON_WEIGHT } else { 1.0 };
    specific * common / owners as f64
}

fn graph(sources: &[Source]) -> Edges {
    let defined = definers(sources);
    let mut edges = Vec::with_capacity(sources.len());
    for (from, source) in sources.iter().enumerate() {
        let mut counts: BTreeMap<&str, (usize, &Vec<usize>)> = BTreeMap::new();
        for word in identifiers(&source.text) {
            if let Some(owners) = defined.get(word) {
                counts.entry(word).or_insert((0, owners)).0 += 1;
            }
        }
        let mut out = Vec::new();
        for (name, (mentions, owners)) in counts {
            let weight = (mentions as f64).sqrt() * importance(name, owners.len());
            out.extend(
                owners
                    .iter()
                    .filter(|to| **to != from)
                    .map(|to| (*to, weight)),
            );
        }
        edges.push(out);
    }
    edges
}

fn concerns(source: &Source, term: &str) -> bool {
    source.path == term
        || source.path.ends_with(&format!("/{term}"))
        || source.path.starts_with(&format!("{term}/"))
        || source
            .declarations
            .iter()
            .any(|found| found.name.as_deref() == Some(term))
}

fn personal(sources: &[Source], focus: &[String]) -> (Vec<f64>, bool) {
    let hits: Vec<bool> = sources
        .iter()
        .map(|source| focus.iter().any(|term| concerns(source, term)))
        .collect();
    let count = hits.iter().filter(|hit| **hit).count();
    if count == 0 {
        let share = 1.0 / sources.len().max(1) as f64;
        return (vec![share; sources.len()], false);
    }
    let share = 1.0 / count as f64;
    let start = hits.iter().map(|hit| if *hit { share } else { 0.0 });
    (start.collect(), true)
}

fn pagerank(edges: &Edges, start: &[f64]) -> Vec<f64> {
    let totals: Vec<f64> = edges
        .iter()
        .map(|out| out.iter().map(|(_, weight)| weight).sum())
        .collect();
    let mut scores = start.to_vec();
    for _ in 0..ITERATIONS {
        let mut next: Vec<f64> = start.iter().map(|share| (1.0 - DAMPING) * share).collect();
        let mut dangling = 0.0;
        for (from, out) in edges.iter().enumerate() {
            if totals[from] <= 0.0 {
                dangling += scores[from];
                continue;
            }
            for (to, weight) in out {
                next[*to] += DAMPING * scores[from] * weight / totals[from];
            }
        }
        for (score, share) in next.iter_mut().zip(start) {
            *score += DAMPING * dangling * share;
        }
        scores = next;
    }
    scores
}

#[cfg(test)]
mod tests {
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
}
