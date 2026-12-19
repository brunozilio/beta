use super::{MAX_ATTEMPTS, MAX_BRANCHES, MAX_CASES, MAX_TERMS, named};
use sdk::workflow::expr::check_path;
use sdk::workflow::{At, Case, Condition, Definition, Join, Kind, Node, Policy};
use std::collections::BTreeSet;

pub(super) fn check(definition: &Definition) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for node in &definition.nodes {
        named(&node.id, "a node's id")?;
        if node.id.contains('/') {
            return Err(format!(
                "node \"{}\" has a / in its id, which child run ids use as a separator; remove it",
                node.id
            ));
        }
        if !seen.insert(node.id.as_str()) {
            return Err(format!(
                "node \"{}\" appears twice; give each node its own id",
                node.id
            ));
        }
    }
    for node in &definition.nodes {
        if let Some(next) = &node.next {
            target(definition, node, next, "next")?;
        }
        kind(definition, node)?;
    }
    Ok(())
}

fn target<'a>(
    definition: &'a Definition,
    node: &Node,
    to: &str,
    what: &str,
) -> Result<&'a Node, String> {
    definition.node(to).ok_or_else(|| {
        format!(
            "node \"{}\" names \"{to}\" as its {what}, but no node has that id; add it or fix the name",
            node.id
        )
    })
}

fn kind(definition: &Definition, node: &Node) -> Result<(), String> {
    match &node.kind {
        Kind::Step {
            policy,
            undo,
            on_error,
        } => {
            self::policy(node, policy)?;
            if let Some(undo) = undo {
                let found = target(definition, node, undo, "undo")?;
                if !matches!(found.kind, Kind::Step { .. }) || found.id == node.id {
                    return Err(format!(
                        "node \"{}\" names \"{undo}\" as its undo, which is not another step; an undo is a step of its own",
                        node.id
                    ));
                }
            }
            if let Some(on_error) = on_error {
                target(definition, node, on_error, "on_error")?;
            }
            Ok(())
        }
        Kind::Parallel { branches, join } => parallel(definition, node, branches, *join),
        Kind::Branch { cases, otherwise } => branch(definition, node, cases, otherwise.as_deref()),
        Kind::Until { at: At::Path(path) } => {
            check_path(path).map_err(|error| format!("node \"{}\": {error}", node.id))
        }
        Kind::Signal { name, .. } => named(name, &format!("the signal of node \"{}\"", node.id)),
        Kind::Sub {
            workflow,
            version,
            on_error,
        } => {
            named(workflow, &format!("the workflow node \"{}\" runs", node.id))?;
            if *version == 0 {
                return Err(format!(
                    "node \"{}\" runs version 0; versions start at 1",
                    node.id
                ));
            }
            if let Some(on_error) = on_error {
                target(definition, node, on_error, "on_error")?;
            }
            Ok(())
        }
        Kind::Sleep { .. } | Kind::Until { .. } => Ok(()),
    }
}

fn policy(node: &Node, policy: &Policy) -> Result<(), String> {
    let retry = &policy.retry;
    if !(1..=MAX_ATTEMPTS).contains(&retry.max_attempts) {
        return Err(format!(
            "node \"{}\" allows {} attempts; allow from 1 to {MAX_ATTEMPTS}",
            node.id, retry.max_attempts
        ));
    }
    if !retry.factor.is_finite() || retry.factor <= 0.0 || !(0.0..=1.0).contains(&retry.jitter) {
        return Err(format!(
            "node \"{}\" needs a retry factor above 0 and a jitter from 0 to 1",
            node.id
        ));
    }
    if let Some(breaker) = &policy.breaker {
        named(
            &breaker.key,
            &format!("the breaker key of node \"{}\"", node.id),
        )?;
        if breaker.failures == 0 {
            return Err(format!(
                "the breaker of node \"{}\" opens after 0 failures; use at least 1",
                node.id
            ));
        }
    }
    Ok(())
}

fn parallel(
    definition: &Definition,
    node: &Node,
    branches: &[String],
    join: Join,
) -> Result<(), String> {
    if branches.is_empty() || branches.len() > MAX_BRANCHES {
        return Err(format!(
            "parallel \"{}\" has {} branches; give it from 1 to {MAX_BRANCHES}",
            node.id,
            branches.len()
        ));
    }
    for (index, branch) in branches.iter().enumerate() {
        target(definition, node, branch, "branch")?;
        if branches.iter().take(index).any(|other| other == branch) {
            return Err(format!(
                "parallel \"{}\" lists the branch \"{branch}\" twice; list it once",
                node.id
            ));
        }
    }
    if let Join::Count(count) = join {
        let fits = usize::try_from(count).is_ok_and(|count| (1..=branches.len()).contains(&count));
        if !fits {
            return Err(format!(
                "parallel \"{}\" waits for {count} of {} branches; wait for 1 to {}",
                node.id,
                branches.len(),
                branches.len()
            ));
        }
    }
    Ok(())
}

fn branch(
    definition: &Definition,
    node: &Node,
    cases: &[Case],
    otherwise: Option<&str>,
) -> Result<(), String> {
    if node.next.is_some() {
        return Err(format!(
            "branch \"{}\" has a next; a branch moves by its cases and otherwise, so remove next",
            node.id
        ));
    }
    if cases.is_empty() || cases.len() > MAX_CASES {
        return Err(format!(
            "branch \"{}\" has {} cases; give it from 1 to {MAX_CASES}",
            node.id,
            cases.len()
        ));
    }
    let Some(otherwise) = otherwise else {
        return Err(format!(
            "branch \"{}\" has no otherwise; add one so the run always knows where to go",
            node.id
        ));
    };
    target(definition, node, otherwise, "otherwise")?;
    let mut terms = 0;
    for case in cases {
        target(definition, node, &case.to, "case target")?;
        condition(node, &case.when, &mut terms)?;
    }
    Ok(())
}

fn condition(node: &Node, condition: &Condition, terms: &mut usize) -> Result<(), String> {
    *terms = terms.saturating_add(1);
    if *terms > MAX_TERMS {
        return Err(format!(
            "branch \"{}\" has conditions of more than {MAX_TERMS} terms; move the rule into a step whose output it reads",
            node.id
        ));
    }
    match condition {
        Condition::Compare { path, .. } | Condition::Exists { path } => {
            check_path(path).map_err(|error| format!("branch \"{}\": {error}", node.id))
        }
        Condition::All(each) | Condition::Any(each) => each
            .iter()
            .try_for_each(|inner| self::condition(node, inner, terms)),
        Condition::Not(inner) => self::condition(node, inner, terms),
    }
}
