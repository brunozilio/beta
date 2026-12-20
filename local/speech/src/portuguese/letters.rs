#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Plain,
    Open,
    Closed,
    Nasal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letter {
    pub base: char,
    pub mark: Mark,
}

impl From<char> for Letter {
    fn from(letter: char) -> Self {
        let (base, mark) = match letter {
            'á' => ('a', Mark::Open),
            'à' | 'ä' => ('a', Mark::Plain),
            'â' => ('a', Mark::Closed),
            'ã' => ('a', Mark::Nasal),
            'é' => ('e', Mark::Open),
            'ê' => ('e', Mark::Closed),
            'è' | 'ë' => ('e', Mark::Plain),
            'í' | 'î' => ('i', Mark::Open),
            'ï' => ('i', Mark::Plain),
            'ó' => ('o', Mark::Open),
            'ô' => ('o', Mark::Closed),
            'õ' => ('o', Mark::Nasal),
            'ò' | 'ö' => ('o', Mark::Plain),
            'ú' | 'û' => ('u', Mark::Open),
            'ñ' => ('ñ', Mark::Plain),
            other => (other, Mark::Plain),
        };
        Letter { base, mark }
    }
}

impl Letter {
    pub fn vowel(self) -> bool {
        matches!(self.base, 'a' | 'e' | 'i' | 'o' | 'u' | 'ü' | 'y')
    }

    pub fn front(self) -> bool {
        matches!(self.base, 'e' | 'i' | 'y')
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Piece {
    Sound(&'static str),
    Vowel(Letter),
    Nasal,
    Lateral,
}

struct Scan<'a> {
    letters: &'a [Letter],
    at: usize,
}

const SOUNDED: &[&str] = &[
    "tranquil",
    "cinquent",
    "frequen",
    "sequen",
    "sequên",
    "frequên",
    "eloquen",
    "delinquen",
    "linguiç",
    "aguent",
    "pinguim",
    "bilíngu",
    "consequ",
    "sequest",
];
const CLICKS: &[&str] = &[
    "táxi", "fixo", "fixa", "anexa", "linux", "sexo", "sexua", "nexo", "anexo", "reflex",
    "complex", "conexão", "flexí", "oxig",
];
const HISSES: &[&str] = &["próxim", "máxim", "trouxe", "auxíl", "auxil"];

impl Scan<'_> {
    fn letter(&self, ahead: usize) -> Option<Letter> {
        self.letters.get(self.at + ahead).copied()
    }

    fn next_is(&self, ahead: usize, options: &str) -> bool {
        self.letter(ahead)
            .is_some_and(|letter| options.contains(letter.base))
    }

    fn before(&self) -> Option<Letter> {
        self.at
            .checked_sub(1)
            .and_then(|at| self.letters.get(at))
            .copied()
    }

    fn vowel(&self, ahead: usize) -> bool {
        self.letter(ahead).is_some_and(Letter::vowel)
    }

    fn front(&self, ahead: usize) -> bool {
        self.letter(ahead).is_some_and(Letter::front)
    }

    fn between(&self) -> bool {
        self.before().is_some_and(Letter::vowel) && self.vowel(1)
    }

    fn pair(&self) -> Option<&'static str> {
        let front = self.front(2);
        Some(match (self.letter(0)?.base, self.letter(1)?.base) {
            ('c', 'h') => "ʃ",
            ('s', 'h') => "ʃ",
            ('l', 'h') => "lj",
            ('n', 'h') => "ɲ",
            ('p', 'h') => "f",
            ('t', 'h') => "t",
            ('r', 'r') => "x",
            ('s', 's') => "s",
            ('s', 'c') | ('x', 'c') if front => "s",
            ('s', 'ç') => "s",
            ('c', 'k') => "k",
            (one, two) if one == two && "bdfglmnpt".contains(one) => single(one)?,
            _ => return None,
        })
    }

    fn back(&self, word: &str) -> Option<(&'static str, usize)> {
        let (hard, rounded) = match self.letter(0)?.base {
            'q' => ("k", "kw"),
            'g' => ("ɡ", "ɡw"),
            _ => return None,
        };
        if !self.next_is(1, "uü") || !self.vowel(2) {
            return None;
        }
        let marked = self
            .letter(1)
            .is_some_and(|letter| letter.mark != Mark::Plain);
        let sounded = self.next_is(1, "ü") || SOUNDED.iter().any(|part| word.contains(part));
        match (self.front(2), marked) {
            (_, true) => None,
            (true, _) if !sounded => Some((hard, 2)),
            _ => Some((rounded, 2)),
        }
    }

    fn hissed(&self) -> &'static str {
        let voiced = self.next_is(1, "bdgjlmnrvz");
        let across = self.at >= 4
            && self.vowel(1)
            && self.letters[self.at - 4..self.at]
                .iter()
                .map(|letter| letter.base)
                .eq("tran".chars());
        match voiced || self.between() || across {
            true => "z",
            false => "s",
        }
    }

    fn crossed(&self, word: &str) -> &'static str {
        let holds = |list: &[&str]| list.iter().any(|part| word.contains(part));
        if holds(CLICKS) || self.at + 1 == self.letters.len() {
            return "ks";
        }
        if holds(HISSES) {
            return "s";
        }
        let after_e = self.before().is_some_and(|letter| letter.base == 'e');
        match (after_e, self.vowel(1), self.at) {
            (true, true, 1) => "z",
            (_, false, _) => "s",
            _ => "ʃ",
        }
    }

    fn rolled(&self) -> &'static str {
        let before = self.before();
        let strong = before.is_none_or(|letter| "nls".contains(letter.base));
        if self.vowel(1) {
            return match (strong, before.is_some_and(Letter::vowel)) {
                (true, _) => "x",
                (_, true) => "ɾ",
                _ => "r",
            };
        }
        match self.letter(1) {
            Some(_) => "ɾə",
            None => "r",
        }
    }

    fn alone(&self, word: &str) -> Option<Piece> {
        let letter = self.letter(0)?;
        let coda = !self.vowel(1) && self.before().is_some_and(Letter::vowel);
        Some(match letter.base {
            _ if letter.vowel() => Piece::Vowel(letter),
            'm' | 'n' if coda => Piece::Nasal,
            'l' if coda => Piece::Lateral,
            'c' if self.front(1) => Piece::Sound("s"),
            'g' if self.front(1) => Piece::Sound("ʒ"),
            's' => Piece::Sound(self.hissed()),
            'z' if self.letter(1).is_none() => Piece::Sound("s"),
            'x' => Piece::Sound(self.crossed(word)),
            'r' => Piece::Sound(self.rolled()),
            other => Piece::Sound(single(other)?),
        })
    }
}

fn single(letter: char) -> Option<&'static str> {
    Some(match letter {
        'b' => "b",
        'c' | 'k' | 'q' => "k",
        'ç' => "s",
        'd' => "d",
        'f' => "f",
        'g' => "ɡ",
        'j' => "ʒ",
        'l' => "l",
        'm' => "m",
        'n' => "n",
        'ñ' => "ɲ",
        'p' => "p",
        't' => "t",
        'v' => "v",
        'w' => "w",
        'z' => "z",
        _ => return None,
    })
}

pub fn pieces(word: &str) -> Vec<Piece> {
    let letters: Vec<Letter> = word.chars().map(Letter::from).collect();
    let mut scan = Scan {
        letters: &letters,
        at: 0,
    };
    let mut found = Vec::new();
    while scan.at < letters.len() {
        if let Some((sound, taken)) = scan.back(word) {
            found.push(Piece::Sound(sound));
            scan.at += taken;
        } else if let Some(sound) = scan.pair() {
            found.push(Piece::Sound(sound));
            scan.at += 2;
        } else {
            found.extend(scan.alone(word));
            scan.at += 1;
        }
    }
    found
}
