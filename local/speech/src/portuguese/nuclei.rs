use super::letters::{Letter, Mark, Piece};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tail {
    None,
    High,
    Back,
    Lateral,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nucleus {
    pub letter: char,
    pub mark: Mark,
    pub tail: Tail,
    pub nasal: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Unit {
    Sound(&'static str),
    Nucleus(Nucleus),
}

fn tail(first: Letter, next: Option<&Piece>, after: &[Piece]) -> Tail {
    let Some(Piece::Vowel(second)) = next else {
        return Tail::None;
    };
    if first.mark == Mark::Nasal {
        return match second.base {
            'o' | 'u' => Tail::Back,
            'e' | 'i' => Tail::High,
            _ => Tail::None,
        };
    }
    let closed = match after {
        [Piece::Nasal | Piece::Lateral, ..] => true,
        [Piece::Sound("ɲ" | "ɾə"), ..] => true,
        [Piece::Vowel(third)] => second.base == 'i' && third.base == 'u',
        [Piece::Sound("r" | "s")] if first.base == 'u' || after[0] == Piece::Sound("r") => true,
        _ => false,
    };
    if second.mark != Mark::Plain || closed {
        return Tail::None;
    }
    match (first.base, second.base) {
        ('a' | 'e' | 'o' | 'u', 'i' | 'y') => Tail::High,
        ('a' | 'e' | 'o' | 'i', 'u') => Tail::Back,
        _ => Tail::None,
    }
}

fn marked(units: &[Unit]) -> bool {
    units.iter().any(|unit| {
        matches!(unit, Unit::Nucleus(nucleus) if matches!(nucleus.mark, Mark::Open | Mark::Closed))
    })
}

fn slides(pieces: &[Piece], at: usize, units: &[Unit]) -> Option<&'static str> {
    let Piece::Vowel(first) = pieces[at] else {
        return None;
    };
    let last = matches!(
        pieces[at + 1..],
        [Piece::Vowel(_)] | [Piece::Vowel(_), Piece::Sound("s")]
    );
    let onset = matches!(units.last(), Some(Unit::Sound(_)));
    if !last || !onset || !marked(units) || first.mark != Mark::Plain {
        return None;
    }
    match first.base {
        'i' => Some("j"),
        'u' => Some("w"),
        _ => None,
    }
}

pub fn units(pieces: &[Piece]) -> Vec<Unit> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(piece) = pieces.get(at) {
        match *piece {
            Piece::Sound(sound) => found.push(Unit::Sound(sound)),
            Piece::Nasal => found.push(Unit::Sound("ŋ")),
            Piece::Lateral => found.push(Unit::Sound("l")),
            Piece::Vowel(letter) => match slides(pieces, at, &found) {
                Some(glide) => found.push(Unit::Sound(glide)),
                None => {
                    let rest = pieces.get(at + 2..).unwrap_or_default();
                    let mut tail = tail(letter, pieces.get(at + 1), rest);
                    at += usize::from(tail != Tail::None);
                    let mut nasal = letter.mark == Mark::Nasal;
                    match pieces.get(at + 1) {
                        Some(Piece::Nasal) => {
                            nasal = true;
                            at += 1;
                        }
                        Some(Piece::Lateral) if tail == Tail::None => {
                            tail = Tail::Lateral;
                            at += 1;
                        }
                        _ => {}
                    }
                    found.push(Unit::Nucleus(Nucleus {
                        letter: if letter.base == 'y' { 'i' } else { letter.base },
                        mark: letter.mark,
                        tail,
                        nasal,
                    }));
                }
            },
        }
        at += 1;
    }
    found
}

pub fn stressed(units: &[Unit], heavy: bool) -> Option<usize> {
    let nuclei: Vec<(usize, Nucleus)> = units
        .iter()
        .enumerate()
        .filter_map(|(at, unit)| match unit {
            Unit::Nucleus(nucleus) => Some((at, *nucleus)),
            Unit::Sound(_) => None,
        })
        .collect();
    let by_mark = |marks: &[Mark]| {
        let mut found = nuclei.iter().rev();
        found.find(|(_, nucleus)| marks.contains(&nucleus.mark))
    };
    if let Some((at, _)) = by_mark(&[Mark::Open, Mark::Closed]).or(by_mark(&[Mark::Nasal])) {
        return Some(*at);
    }
    let (last, nucleus) = *nuclei.last()?;
    let open = !heavy && matches!(units[last + 1..], [] | [Unit::Sound("s" | "z")]);
    let light = match (nucleus.nasal, nucleus.tail) {
        (true, _) => matches!(nucleus.letter, 'a' | 'e'),
        (false, Tail::None) => matches!(nucleus.letter, 'a' | 'e' | 'o'),
        _ => false,
    };
    let before = nuclei.len().checked_sub(2).map(|at| nuclei[at].0);
    match open && light {
        true => before.or(Some(last)),
        false => Some(last),
    }
}
