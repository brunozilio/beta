use super::Folder;
use crate::state::{Cursor, Fan, Frame, Stage, State, absent};
use json::Value;
use sdk::{Case, Definition, Join, Kind};

pub(crate) fn choose<'a>(
    cases: &'a [Case],
    otherwise: Option<&'a str>,
    state: &Value,
) -> Option<&'a str> {
    let found = cases.iter().find(|case| case.when.holds(state));
    found.map(|case| case.to.as_str()).or(otherwise)
}

pub(crate) fn enter(
    def: &Definition,
    state: &mut State,
    index: usize,
    to: &str,
    carry: Option<Value>,
) -> Result<(), String> {
    let node = def.node(to).ok_or_else(|| {
        format!(
            "the node {to} is not in {} version {}",
            def.name, def.version
        )
    })?;
    let visit = state.next_visit(to)?;
    let cursor = state
        .cursors
        .get_mut(index)
        .ok_or_else(|| format!("the token that should enter {to} is gone"))?;
    cursor.node = to.to_string();
    cursor.visit = visit;
    cursor.stage = match node.kind {
        Kind::Step { .. } => Stage::Ready { attempt: 1 },
        _ => Stage::Entered,
    };
    cursor.first_scheduled = None;
    cursor.failure = None;
    if let Some(carry) = carry {
        cursor.carry = carry;
    }
    Ok(())
}

impl Folder<'_> {
    pub(super) fn transitioned(&mut self, from: &str, to: &str) -> Result<(), String> {
        if self.state.frozen() {
            return Err(format!(
                "a move from {from} to {to} comes after the run began to end"
            ));
        }
        if self.state.transitions >= self.def.max_transitions {
            return Err(format!(
                "the move from {from} to {to} passes max_transitions ({})",
                self.def.max_transitions
            ));
        }
        let index = self
            .state
            .cursors
            .iter()
            .position(|cursor| cursor.node == from);
        let index = index.ok_or_else(|| format!("no token is at {from} to move to {to}"))?;
        let carry = self.legal(index, to)?;
        self.state.transitions = self.state.transitions.saturating_add(1);
        enter(self.def, self.state, index, to, carry)
    }

    fn legal(&self, index: usize, to: &str) -> Result<Option<Value>, String> {
        let cursor = self.state.cursors.get(index).ok_or("the token is gone")?;
        let node = self
            .def
            .node(&cursor.node)
            .ok_or("the token stands on no node")?;
        let state = self.state.value();
        let moves = match (&cursor.stage, &node.kind) {
            (Stage::Done, _) if node.next.as_deref() == Some(to) => Some(None),
            (Stage::Failed { failure }, Kind::Step { on_error, .. })
                if on_error.as_deref() == Some(to) =>
            {
                Some(Some(failure.to_json()))
            }
            (Stage::Entered, Kind::Branch { cases, otherwise })
                if choose(cases, otherwise.as_deref(), &state) == Some(to) =>
            {
                Some(None)
            }
            _ => None,
        };
        moves.ok_or_else(|| {
            format!(
                "the token at {} cannot move to {to} from where it stands",
                cursor.node
            )
        })
    }

    pub(super) fn started(&mut self, node: &str, visit: u32, branch: &str) -> Result<(), String> {
        if self.state.frozen() {
            return Err(format!(
                "branch {branch} of {node} starts after the run began to end"
            ));
        }
        let def = self.def;
        let Some(Kind::Parallel { branches, join }) = def.node(node).map(|found| &found.kind)
        else {
            return Err(format!(
                "{node} is not a parallel node, so it starts no branch"
            ));
        };
        let index = self
            .state
            .find(node, visit)
            .ok_or_else(|| absent(node, visit))?;
        let parent = self.state.cursors.get(index).ok_or("the token is gone")?;
        let started = self.state.fan(node, visit).map_or(0, |fan| fan.started);
        if parent.stage != Stage::Entered
            || branches.get(started).map(String::as_str) != Some(branch)
        {
            return Err(format!(
                "branch {branch} of {node} (visit {visit}) starts out of order"
            ));
        }
        let mut frames = parent.frames.clone();
        frames.push(Frame {
            parallel: node.to_string(),
            visit,
            branch: branch.to_string(),
        });
        let carry = parent.carry.clone();
        self.count_started(node, visit, *join, branches.len());
        self.state.cursors.push(Cursor {
            node: String::new(),
            visit: 0,
            stage: Stage::Entered,
            carry,
            frames,
            first_scheduled: None,
            failure: None,
        });
        let last = self.state.cursors.len().saturating_sub(1);
        enter(def, self.state, last, branch, None)?;
        if started.saturating_add(1) == branches.len() {
            self.cursor(node, visit)?.stage = Stage::Joining;
        }
        Ok(())
    }

    fn count_started(&mut self, node: &str, visit: u32, join: Join, branches: usize) {
        let fans = &mut self.state.fans;
        let held = fans
            .iter()
            .position(|fan| fan.node == node && fan.visit == visit);
        let index = held.unwrap_or_else(|| {
            fans.push(Fan {
                node: node.to_string(),
                visit,
                join,
                branches,
                started: 0,
                joined: Vec::new(),
            });
            fans.len().saturating_sub(1)
        });
        if let Some(fan) = fans.get_mut(index) {
            fan.started = fan.started.saturating_add(1);
        }
    }

    pub(super) fn joined(&mut self, node: &str, visit: u32, branch: &str) -> Result<(), String> {
        if self.state.frozen() {
            return Err(format!(
                "branch {branch} of {node} joins after the run began to end"
            ));
        }
        let frame = Frame {
            parallel: node.to_string(),
            visit,
            branch: branch.to_string(),
        };
        let def = self.def;
        let ended = |cursor: &Cursor| {
            cursor.frames.last() == Some(&frame)
                && cursor.stage == Stage::Done
                && def
                    .node(&cursor.node)
                    .is_some_and(|found| found.next.is_none())
        };
        let index = self.state.cursors.iter().position(ended);
        let index = index.ok_or_else(|| {
            format!("branch {branch} of {node} (visit {visit}) has not reached its end")
        })?;
        let parent = self
            .state
            .cursors
            .iter()
            .find(|cursor| cursor.is(node, visit));
        if parent.is_none_or(|parent| parent.stage != Stage::Joining) {
            return Err(format!(
                "{node} (visit {visit}) is not waiting for its branches"
            ));
        }
        let cursor = self.state.cursors.remove(index);
        let fan = self
            .state
            .fans
            .iter_mut()
            .find(|fan| fan.node == node && fan.visit == visit);
        let fan = fan.ok_or_else(|| format!("{node} (visit {visit}) has no branches running"))?;
        fan.joined.push((branch.to_string(), cursor.carry));
        if fan.join.holds(fan.joined.len(), fan.branches) {
            let carry = Value::Object(fan.joined.clone());
            self.close(node, visit, carry)?;
        }
        Ok(())
    }

    fn close(&mut self, node: &str, visit: u32, carry: Value) -> Result<(), String> {
        let parent = self.cursor(node, visit)?;
        parent.stage = Stage::Done;
        parent.carry = carry;
        self.state
            .cursors
            .retain(|cursor| !cursor.within(node, visit));
        self.state
            .fans
            .retain(|fan| !(fan.node == node && fan.visit == visit));
        self.state.prune();
        Ok(())
    }
}
