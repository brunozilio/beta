use super::letters::{Mark, pieces};
use super::lexicon;
use super::nuclei::{Nucleus, Tail, Unit, stressed, units};

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Before,
    Stressed,
    After,
    Last,
}

struct Around<'a> {
    place: Place,
    open: bool,
    next: Option<&'a str>,
}

fn nasal(nucleus: Nucleus, around: &Around) -> String {
    let lips = around
        .next
        .is_some_and(|sound| sound.starts_with(['p', 'b']));
    let close = if lips { "m" } else { "ŋ" };
    let final_one = around.next.is_none();
    match (nucleus.letter, nucleus.tail) {
        ('a', Tail::Back) => "ɐ\u{303}ʊ\u{303}".to_string(),
        ('a', Tail::High) => "ɐ\u{303}y".to_string(),
        ('o', Tail::High) => "o\u{303}j".to_string(),
        ('a', _) if nucleus.mark == Mark::Nasal => "ɐ\u{303}".to_string(),
        ('a', _) if final_one => "ɐ\u{303}ʊ\u{303}".to_string(),
        ('a', _) => format!("ɐ\u{303}{close}"),
        ('e', _) => format!("A{close}"),
        ('u', _) => format!("u\u{303}{close}"),
        (letter, _) => format!("{letter}{close}"),
    }
}

fn gliding(nucleus: Nucleus, open: bool, stressed: bool) -> &'static str {
    match (nucleus.letter, nucleus.tail, open) {
        ('a', Tail::High, _) => "I",
        ('a', _, _) => "W",
        ('e', Tail::High, true) => "ɛɪ",
        ('e', Tail::High, false) => "A",
        ('e', _, true) => "ɛʊ",
        ('e', _, false) => "eʊ",
        ('o', Tail::High, true) => "Y",
        ('o', Tail::High, false) => "oɪ",
        ('o', Tail::Lateral, true) => "ɔl",
        ('o', Tail::Lateral, false) if stressed => "ol",
        ('u', Tail::Lateral, _) if stressed => "ul",
        ('o', _, _) => "ow",
        ('i', _, _) => "iʊ",
        ('u', Tail::High, _) => "uɪ",
        _ => "uw",
    }
}

fn plain(nucleus: Nucleus, around: &Around) -> &'static str {
    let hums = around
        .next
        .is_some_and(|sound| sound.starts_with(['m', 'n', 'ɲ']));
    match (nucleus.letter, around.place) {
        ('a', Place::Stressed) if hums => "ɐ\u{303}",
        ('a', Place::Before) if around.next == Some("ɲ") => "ɐ\u{303}",
        ('a', Place::Before) if hums => "æ",
        ('a', Place::After | Place::Last) => "æ",
        ('a', _) => "a",
        ('e', Place::Stressed) if around.open => "ɛ",
        ('e', Place::Last) => "y",
        ('e', _) => "e",
        ('o', Place::Stressed) if around.open => "ɔ",
        ('o', Place::Last) => "ʊ",
        ('o', _) => "o",
        ('i', _) => "i",
        ('u', Place::Last) => "ʊ",
        _ => "u",
    }
}

fn voiced(nucleus: Nucleus, around: &Around) -> String {
    if nucleus.nasal {
        return nasal(nucleus, around);
    }
    match nucleus.tail {
        Tail::None => plain(nucleus, around).to_string(),
        _ => gliding(nucleus, around.open, around.place == Place::Stressed).to_string(),
    }
}

fn softened(sound: &'static str, next: &str) -> &'static str {
    match (sound, next.starts_with(['i', 'y', 'j'])) {
        ("t", true) => "ʧ",
        ("d", true) => "ʤ",
        _ => sound,
    }
}

fn opens(word: &str, nucleus: Nucleus) -> bool {
    match nucleus.mark {
        Mark::Open => true,
        Mark::Closed | Mark::Nasal => false,
        Mark::Plain => lexicon::open(word, nucleus.tail == Tail::Lateral),
    }
}

fn minor(nuclei: &[usize], main: usize) -> Option<usize> {
    let before = nuclei.iter().filter(|at| **at < main).count();
    let after = nuclei.len() - before - 1;
    match before >= 2 || before == 1 && after > 0 {
        true => nuclei.first().copied(),
        false => None,
    }
}

pub fn of(word: &str) -> String {
    let mut units = units(&pieces(word));
    if let Some(Unit::Sound("b" | "d" | "ɡ" | "k" | "p" | "t")) = units.last() {
        units.push(Unit::Sound("y"));
    }
    let main = stressed(&units, word.ends_with('z'));
    let places = units.iter().enumerate();
    let nuclei: Vec<usize> = places
        .filter_map(|(at, unit)| matches!(unit, Unit::Nucleus(_)).then_some(at))
        .collect();
    let minor = main.and_then(|main| minor(&nuclei, main));
    let mut said: Vec<String> = Vec::with_capacity(units.len());
    for (at, unit) in units.iter().enumerate() {
        said.push(match unit {
            Unit::Sound(sound) => (*sound).to_string(),
            Unit::Nucleus(nucleus) => {
                let ends = matches!(units[at + 1..], [] | [Unit::Sound("s" | "z")]);
                let place = match main.map(|main| at.cmp(&main)) {
                    Some(std::cmp::Ordering::Less) => Place::Before,
                    Some(std::cmp::Ordering::Greater) if ends => Place::Last,
                    Some(std::cmp::Ordering::Greater) => Place::After,
                    _ => Place::Stressed,
                };
                let next = match units.get(at + 1) {
                    Some(Unit::Sound(sound)) => Some(*sound),
                    _ => None,
                };
                let open = place == Place::Stressed && opens(word, *nucleus);
                let mark = match (main == Some(at), minor == Some(at)) {
                    (true, _) => "ˈ",
                    (_, true) => "ˌ",
                    _ => "",
                };
                let around = Around { place, open, next };
                format!("{mark}{}", voiced(*nucleus, &around))
            }
        });
    }
    for at in 0..units.len() {
        if let (Unit::Sound(sound), Some(next)) = (units[at], said.get(at + 1)) {
            said[at] = softened(sound, next.trim_start_matches(['ˈ', 'ˌ'])).to_string();
        }
    }
    said.concat()
}
