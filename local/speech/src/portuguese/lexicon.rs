const WHOLE: &str = include_str!("lexicon/whole.tsv");
const OPEN: &str = include_str!("lexicon/open.txt");
const CLOSED: &str = include_str!("lexicon/closed.txt");
const OPEN_ENDINGS: &str = include_str!("lexicon/open_endings.txt");
const CLOSED_ENDINGS: &str = include_str!("lexicon/closed_endings.txt");

pub fn whole(word: &str) -> Option<&'static str> {
    let mut pairs = WHOLE.lines().filter_map(|line| line.split_once('\t'));
    pairs.find(|(name, _)| *name == word).map(|(_, said)| said)
}

fn lists(list: &str, word: &str) -> bool {
    list.lines().any(|line| line == word)
}

fn ends(list: &str, word: &str) -> bool {
    list.lines().any(|end| word.ends_with(end))
}

pub fn open(word: &str, lateral: bool) -> bool {
    if lists(OPEN, word) {
        return true;
    }
    if lists(CLOSED, word) || ends(CLOSED_ENDINGS, word) {
        return false;
    }
    lateral || ends(OPEN_ENDINGS, word.strip_suffix('s').unwrap_or(word))
}
