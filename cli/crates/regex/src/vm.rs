use crate::class::{fold, is_word};
use crate::compile::Inst;
use crate::parse::Assert;

struct Threads {
    seen: Vec<bool>,
    list: Vec<usize>,
}

struct Place {
    before: Option<char>,
    after: Option<char>,
}

impl Threads {
    fn new(size: usize) -> Threads {
        Threads {
            seen: vec![false; size],
            list: Vec::with_capacity(size),
        }
    }

    fn clear(&mut self) {
        for pc in self.list.drain(..) {
            if let Some(seen) = self.seen.get_mut(pc) {
                *seen = false;
            }
        }
    }

    fn add(&mut self, program: &[Inst], start: usize, place: &Place) {
        let mut stack = vec![start];
        while let Some(pc) = stack.pop() {
            match self.seen.get_mut(pc) {
                Some(seen) if !*seen => *seen = true,
                _ => continue,
            }
            self.list.push(pc);
            match program.get(pc) {
                Some(Inst::Jump(to)) => stack.push(*to),
                Some(Inst::Split(first, second)) => {
                    stack.push(*second);
                    stack.push(*first);
                }
                Some(Inst::Assert(kind)) if holds(*kind, place) => stack.push(pc + 1),
                _ => {}
            }
        }
    }
}

fn holds(kind: Assert, place: &Place) -> bool {
    let word = |c: Option<char>| c.is_some_and(is_word);
    match kind {
        Assert::Start => place.before.is_none(),
        Assert::End => place.after.is_none(),
        Assert::Boundary => word(place.before) != word(place.after),
        Assert::NotBoundary => word(place.before) == word(place.after),
    }
}

fn weight(inst: &Inst) -> usize {
    match inst {
        Inst::Class(class) => 1 + class.items.len(),
        _ => 1,
    }
}

fn accepts(inst: &Inst, c: char, ignore_case: bool) -> bool {
    match inst {
        Inst::Char(expected) if ignore_case => fold(c) == *expected,
        Inst::Char(expected) => c == *expected,
        Inst::Any => c != '\n',
        Inst::Class(class) => class.matches(c, ignore_case),
        _ => false,
    }
}

pub fn run(program: &[Inst], text: &str, ignore_case: bool, fuel: &mut usize) -> Option<bool> {
    let mut current = Threads::new(program.len());
    let mut next = Threads::new(program.len());
    let mut chars = text.chars().peekable();
    let mut before = None;
    loop {
        let place = Place {
            before,
            after: chars.peek().copied(),
        };
        current.add(program, 0, &place);
        if current
            .list
            .iter()
            .any(|pc| program.get(*pc) == Some(&Inst::Match))
        {
            return Some(true);
        }
        let Some(c) = chars.next() else {
            return Some(false);
        };
        let place = Place {
            before: Some(c),
            after: chars.peek().copied(),
        };
        for pc in &current.list {
            let Some(inst) = program.get(*pc) else {
                continue;
            };
            *fuel = fuel.checked_sub(weight(inst))?;
            if accepts(inst, c, ignore_case) {
                next.add(program, pc + 1, &place);
            }
        }
        current.clear();
        std::mem::swap(&mut current, &mut next);
        before = Some(c);
    }
}
