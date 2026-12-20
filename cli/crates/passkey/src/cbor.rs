const DEEPEST: usize = 8;
const MOST: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Whole(i64),
    Bytes(Vec<u8>),
    Text(String),
    List(Vec<Item>),
    Map(Vec<(Item, Item)>),
    Simple(u8),
}

impl Item {
    pub fn get(&self, key: &Item) -> Option<&Item> {
        let Item::Map(pairs) = self else {
            return None;
        };
        let found = pairs.iter().find(|(each, _)| each == key);
        found.map(|(_, value)| value)
    }

    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            Item::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }
}

struct Reader<'a> {
    rest: &'a [u8],
    left: usize,
}

pub fn first(bytes: &[u8]) -> Option<(Item, &[u8])> {
    let mut reader = Reader {
        rest: bytes,
        left: MOST,
    };
    let item = reader.item(0)?;
    Some((item, reader.rest))
}

pub fn whole(bytes: &[u8]) -> Option<Item> {
    first(bytes)
        .filter(|(_, rest)| rest.is_empty())
        .map(|(item, _)| item)
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.rest.split_at_checked(count)?;
        self.rest = rest;
        Some(taken)
    }

    fn argument(&mut self, short: u8) -> Option<u64> {
        let count = match short {
            0..=23 => return Some(u64::from(short)),
            24..=27 => 1usize << (short - 24),
            _ => return None,
        };
        let digits = self.take(count)?;
        let join = |whole: u64, byte: &u8| whole << 8 | u64::from(*byte);
        Some(digits.iter().fold(0, join))
    }

    fn item(&mut self, depth: usize) -> Option<Item> {
        self.left = self.left.checked_sub(1)?;
        if depth > DEEPEST {
            return None;
        }
        let head = *self.take(1)?.first()?;
        let (kind, short) = (head >> 5, head & 31);
        if kind == 7 {
            return (20..=23).contains(&short).then_some(Item::Simple(short));
        }
        let argument = self.argument(short)?;
        let count = usize::try_from(argument).ok()?;
        match kind {
            0 => i64::try_from(argument).ok().map(Item::Whole),
            1 => i64::try_from(argument)
                .ok()
                .map(|value| Item::Whole(!value)),
            2 => self.take(count).map(|bytes| Item::Bytes(bytes.to_vec())),
            3 => {
                let text = self.take(count)?.to_vec();
                String::from_utf8(text).ok().map(Item::Text)
            }
            4 => self.list(count, depth),
            5 => self.map(count, depth),
            _ => None,
        }
    }

    fn list(&mut self, count: usize, depth: usize) -> Option<Item> {
        if count > self.left {
            return None;
        }
        let items: Option<Vec<Item>> = (0..count).map(|_| self.item(depth + 1)).collect();
        items.map(Item::List)
    }

    fn map(&mut self, count: usize, depth: usize) -> Option<Item> {
        if count > self.left {
            return None;
        }
        let mut pairs: Vec<(Item, Item)> = Vec::new();
        for _ in 0..count {
            let key = self.item(depth + 1)?;
            if pairs.iter().any(|(each, _)| *each == key) {
                return None;
            }
            pairs.push((key, self.item(depth + 1)?));
        }
        Some(Item::Map(pairs))
    }
}

#[cfg(test)]
mod tests;
