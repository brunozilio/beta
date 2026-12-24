use crate::card::Card;
use crate::flow::Flow;
use crate::opinion::checked::{self, Checked};
use crate::opinion::prompts::{asking, asking_again};
use crate::opinion::shown::moved;
use crate::opinion::{KEY, LEFT, Reading, is_reading};
use crate::tally;
use crate::threads::Changed;
use crate::value::{cut, figure, set, string, within};

const PART: &str = "part";
const SAID: usize = 4_000;

#[derive(Debug, Default, PartialEq)]
pub struct Unread {
    pub why: String,
    pub passing: bool,
    said: String,
}

impl From<String> for Unread {
    fn from(why: String) -> Unread {
        let (passing, said) = (false, String::new());
        Unread { why, passing, said }
    }
}

impl Unread {
    pub fn kept(&self, card: &mut Card) {
        let held = within(&mut card.0, KEY).filter(|_| !self.said.is_empty());
        if let Some(held) = held {
            set(held, "answer", string(&self.said));
        }
    }
}

impl Flow {
    fn turns_to(&self, id: &str, reading: &Reading, at: usize) -> bool {
        if at == 0 {
            return true;
        }
        let part = |card: &mut Card| {
            let reads = is_reading(card, &reading.id);
            if let Some(held) = within(&mut card.0, KEY).filter(|_| reads) {
                set(held, PART, figure(at as u64 + 1));
            }
            reads
        };
        self.store.change(id, part) == Some(true)
    }

    fn answered(
        &self,
        id: &str,
        reading: &Reading,
        (words, cost): (Result<String, String>, &mut f64),
    ) -> Result<String, Unread> {
        let (answer, result) = self.read(id, reading, words);
        *cost += tally::cost(result.as_ref());
        if let Some(result) = &result {
            self.store
                .changed((id, false), |card| tally::kept(card, result));
        }
        answer
    }

    fn read_part(
        &self,
        id: &str,
        (reading, at): (&Reading, usize),
        lines: &[Changed],
        cost: &mut f64,
    ) -> Result<Checked, Unread> {
        let mark = self.random.uuid();
        let card = self.card(id);
        let words = card.map(|card| asking(&card, (&reading.parts, at), &mark));
        let said = self.answered(id, reading, (words, &mut *cost))?;
        let why = match checked::read(&said, lines) {
            Ok(found) => return Ok(found),
            Err(why) if said.trim().is_empty() => return Err(why.into()),
            Err(why) => why,
        };
        if !self.reads(id, &reading.id) {
            return Err(LEFT.to_string().into());
        }
        let words = Ok(asking_again(&said, &self.random.uuid()));
        let again = self.answered(id, reading, (words, cost));
        let found = again.and_then(|again| Ok(checked::read(&again, lines)?));
        let said = cut(said.trim(), SAID);
        found.map_err(|Unread { passing, .. }| Unread { why, passing, said })
    }

    pub(super) fn read_all(
        &self,
        id: &str,
        reading: &Reading,
        lines: &[Changed],
    ) -> (Result<Checked, Unread>, f64) {
        let mut whole: Option<Checked> = None;
        let mut cost = 0.0;
        for at in 0..reading.parts.len() {
            if !self.turns_to(id, reading, at) {
                return (Err(LEFT.to_string().into()), cost);
            }
            match self.read_part(id, (reading, at), lines, &mut cost) {
                Ok(found) => match whole.as_mut() {
                    Some(whole) => whole.join(found),
                    None => whole = Some(found),
                },
                Err(why) => return (Err(why), cost),
            }
        }
        let mut whole = whole.unwrap_or_default();
        let moved = moved(&reading.diff);
        let files = reading.parts.iter().flat_map(|part| &part.files);
        let files = files.chain(&moved);
        whole.risk = whole.risk.map(|risk| risk.over(files));
        (Ok(whole), cost)
    }
}
