use crate::class::{Class, fold};
use crate::parse::{Assert, Node};

const MAX_PROGRAM: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inst {
    Char(char),
    Any,
    Class(Class),
    Assert(Assert),
    Split(usize, usize),
    Jump(usize),
    Match,
}

struct Compiler {
    program: Vec<Inst>,
    ignore_case: bool,
}

pub fn compile(node: &Node, ignore_case: bool) -> Result<Vec<Inst>, String> {
    let mut compiler = Compiler {
        program: Vec::new(),
        ignore_case,
    };
    compiler.emit(node)?;
    compiler.program.push(Inst::Match);
    Ok(compiler.program)
}

impl Compiler {
    fn push(&mut self, inst: Inst) -> Result<usize, String> {
        if self.program.len() >= MAX_PROGRAM {
            return Err(format!(
                "the pattern expands past {MAX_PROGRAM} steps; use smaller repeat counts"
            ));
        }
        self.program.push(inst);
        Ok(self.program.len() - 1)
    }

    fn patch(&mut self, at: usize, inst: Inst) {
        if let Some(slot) = self.program.get_mut(at) {
            *slot = inst;
        }
    }

    fn emit(&mut self, node: &Node) -> Result<(), String> {
        match node {
            Node::Char(c) => {
                let c = if self.ignore_case { fold(*c) } else { *c };
                self.push(Inst::Char(c))?;
            }
            Node::Any => {
                self.push(Inst::Any)?;
            }
            Node::Class(class) => {
                self.push(Inst::Class(class.clone()))?;
            }
            Node::Assert(kind) => {
                self.push(Inst::Assert(*kind))?;
            }
            Node::Concat(items) => {
                for item in items {
                    self.emit(item)?;
                }
            }
            Node::Alt(branches) => self.alternation(branches)?,
            Node::Repeat(inner, min, max) => self.repeat(inner, *min, *max)?,
        }
        Ok(())
    }

    fn alternation(&mut self, branches: &[Node]) -> Result<(), String> {
        let mut jumps = Vec::new();
        let last = branches.len().saturating_sub(1);
        for (index, branch) in branches.iter().enumerate() {
            if index == last {
                self.emit(branch)?;
                break;
            }
            let split = self.push(Inst::Split(0, 0))?;
            self.emit(branch)?;
            jumps.push(self.push(Inst::Jump(0))?);
            let next = self.program.len();
            self.patch(split, Inst::Split(split + 1, next));
        }
        let end = self.program.len();
        for jump in jumps {
            self.patch(jump, Inst::Jump(end));
        }
        Ok(())
    }

    fn repeat(&mut self, inner: &Node, min: u32, max: Option<u32>) -> Result<(), String> {
        for _ in 0..min {
            self.emit(inner)?;
        }
        let Some(max) = max else {
            let start = self.push(Inst::Split(0, 0))?;
            self.emit(inner)?;
            self.push(Inst::Jump(start))?;
            let end = self.program.len();
            self.patch(start, Inst::Split(start + 1, end));
            return Ok(());
        };
        for _ in min..max {
            let split = self.push(Inst::Split(0, 0))?;
            self.emit(inner)?;
            let end = self.program.len();
            self.patch(split, Inst::Split(split + 1, end));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    fn program(pattern: &str) -> Vec<Inst> {
        compile(&parse(pattern).unwrap(), false).unwrap()
    }

    #[test]
    fn a_star_loops_back_to_its_split() {
        assert_eq!(
            program("a*"),
            vec![
                Inst::Split(1, 3),
                Inst::Char('a'),
                Inst::Jump(0),
                Inst::Match
            ]
        );
    }

    #[test]
    fn an_alternation_jumps_past_the_other_branches() {
        assert_eq!(
            program("a|b"),
            vec![
                Inst::Split(1, 3),
                Inst::Char('a'),
                Inst::Jump(4),
                Inst::Char('b'),
                Inst::Match
            ]
        );
    }

    #[test]
    fn ignoring_case_stores_folded_characters() {
        let folded = compile(&parse("A").unwrap(), true).unwrap();
        assert_eq!(folded[0], Inst::Char('a'));
    }

    #[test]
    fn a_repeat_that_expands_too_far_is_refused() {
        let node = parse("(a{1000}){1000}").unwrap();
        assert!(
            compile(&node, false)
                .unwrap_err()
                .contains("smaller repeat")
        );
    }
}
