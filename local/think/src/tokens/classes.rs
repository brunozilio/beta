const TABLE: &str = include_str!("classes.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Letter,
    Mark,
    Number,
    Space,
    Other,
}

pub struct Classes {
    ranges: Vec<(u32, u32, Class)>,
}

fn row(line: &str) -> Option<(u32, u32, Class)> {
    let mut fields = line.split_whitespace();
    let start = u32::from_str_radix(fields.next()?, 16).ok()?;
    let end = u32::from_str_radix(fields.next()?, 16).ok()?;
    let class = match fields.next()? {
        "l" => Class::Letter,
        "m" => Class::Mark,
        "n" => Class::Number,
        "s" => Class::Space,
        _ => return None,
    };
    Some((start, end, class))
}

impl Classes {
    pub fn new() -> Self {
        Classes {
            ranges: TABLE.lines().filter_map(row).collect(),
        }
    }

    pub fn of(&self, letter: char) -> Class {
        let point = letter as u32;
        let after = self.ranges.partition_point(|(start, _, _)| *start <= point);
        match after.checked_sub(1).and_then(|at| self.ranges.get(at)) {
            Some((_, end, class)) if point <= *end => *class,
            _ => Class::Other,
        }
    }
}
