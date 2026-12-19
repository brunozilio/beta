use crate::workflow::{MAX_NODES, check, check_all};
use json::Value;
use sdk::workflow::{At, Breaker, Condition, Definition, Join, Kind, Op, Policy};
use testkit::workflow::workflow;

fn refused(def: &Definition) -> String {
    check(def).expect_err("the definition should be refused")
}

fn always() -> Condition {
    Condition::Exists {
        path: "input".to_string(),
    }
}

#[test]
fn a_plain_chain_is_accepted() {
    check(&workflow("line").chain(&["a", "b", "c"]).build()).unwrap();
}

#[test]
fn a_workflow_without_nodes_is_refused() {
    assert!(refused(&workflow("empty").build()).contains("holds from 1 to"));
}

#[test]
fn a_workflow_with_too_many_nodes_is_refused_with_a_way_out() {
    let ids: Vec<String> = (0..=MAX_NODES).map(|index| format!("n{index}")).collect();
    let named: Vec<&str> = ids.iter().map(String::as_str).collect();
    let error = refused(&workflow("big").chain(&named).build());
    assert!(error.contains("split it into child workflows"));
}

#[test]
fn an_empty_or_overlong_name_is_refused() {
    assert!(refused(&workflow(" ").step("a").build()).contains("is empty"));
    let long = "x".repeat(200);
    assert!(refused(&workflow("w").step(&long).build()).contains("longer than 128"));
}

#[test]
fn a_start_that_names_no_node_is_refused() {
    let error = refused(&workflow("w").step("a").start("ghost").build());
    assert!(error.contains("the start \"ghost\" is not a node"));
}

#[test]
fn a_max_transitions_of_zero_is_refused() {
    let error = refused(&workflow("w").max_transitions(0).step("a").build());
    assert!(error.contains("max_transitions must be from 1"));
}

#[test]
fn a_duplicate_id_is_refused_naming_it() {
    let error = refused(&workflow("w").step("a").next("a").step("a").build());
    assert!(error.contains("node \"a\" appears twice"));
}

#[test]
fn an_id_with_a_slash_is_refused() {
    assert!(refused(&workflow("w").step("a/b").build()).contains("has a / in its id"));
}

#[test]
fn a_next_that_names_no_node_is_refused() {
    let error = refused(&workflow("w").step("a").next("ghost").build());
    assert!(error.contains("node \"a\" names \"ghost\" as its next"));
}

#[test]
fn an_unreachable_node_is_refused() {
    let error = refused(&workflow("w").step("a").step("island").build());
    assert!(error.contains("node \"island\" cannot be reached"));
}

#[test]
fn an_undo_that_is_not_a_step_is_refused() {
    let def = workflow("w").step("a").undo("nap").sleep("nap", 5).build();
    assert!(refused(&def).contains("not another step"));
}

#[test]
fn an_undo_that_names_its_own_step_is_refused() {
    let def = workflow("w").step("a").undo("a").build();
    assert!(refused(&def).contains("not another step"));
}

#[test]
fn an_undo_reached_by_the_flow_is_refused() {
    let def = workflow("w")
        .step("a")
        .undo("u")
        .next("u")
        .step("u")
        .build();
    assert!(refused(&def).contains("is the undo of a step"));
}

#[test]
fn an_undo_with_a_next_is_refused() {
    let def = workflow("w")
        .step("a")
        .undo("u")
        .step("u")
        .next("a")
        .build();
    assert!(refused(&def).contains("remove its next, on_error and undo"));
}

#[test]
fn an_undo_reached_only_as_an_undo_counts_as_reachable() {
    check(&workflow("w").step("a").undo("u").step("u").build()).unwrap();
}

#[test]
fn an_on_error_that_names_no_node_is_refused() {
    let def = workflow("w").step("a").on_error("ghost").build();
    assert!(refused(&def).contains("as its on_error"));
}

#[test]
fn a_policy_without_attempts_is_refused() {
    let def = workflow("w")
        .step("a")
        .policy(crate::workflow::testing::retrying(0))
        .build();
    assert!(refused(&def).contains("allows 0 attempts"));
}

#[test]
fn a_policy_with_a_jitter_above_one_is_refused() {
    let mut policy = Policy::default();
    policy.retry.jitter = 2.0;
    let def = workflow("w").step("a").policy(policy).build();
    assert!(refused(&def).contains("jitter from 0 to 1"));
}

#[test]
fn a_breaker_that_opens_after_no_failure_is_refused() {
    let policy = Policy {
        breaker: Some(Breaker {
            key: "api".to_string(),
            failures: 0,
            cooldown: 10,
        }),
        ..Policy::default()
    };
    let def = workflow("w").step("a").policy(policy).build();
    assert!(refused(&def).contains("opens after 0 failures"));
}

#[test]
fn a_parallel_without_branches_is_refused() {
    let def = workflow("w").parallel("fan", &[], Join::All).build();
    assert!(refused(&def).contains("has 0 branches"));
}

#[test]
fn a_parallel_that_lists_a_branch_twice_is_refused() {
    let def = workflow("w")
        .parallel("fan", &["x", "x"], Join::All)
        .step("x")
        .build();
    assert!(refused(&def).contains("lists the branch \"x\" twice"));
}

#[test]
fn a_join_count_above_the_branches_is_refused() {
    let def = workflow("w")
        .parallel("fan", &["x", "y"], Join::Count(3))
        .step("x")
        .step("y")
        .build();
    assert!(refused(&def).contains("waits for 3 of 2 branches"));
}

#[test]
fn a_join_count_of_zero_is_refused() {
    let def = workflow("w")
        .parallel("fan", &["x"], Join::Count(0))
        .step("x")
        .build();
    assert!(refused(&def).contains("waits for 0 of 1"));
}

#[test]
fn a_branch_that_jumps_into_another_branch_is_refused() {
    let def = workflow("w")
        .parallel("fan", &["x", "y"], Join::All)
        .step("x")
        .next("y")
        .step("y")
        .build();
    let error = refused(&def);
    assert!(error.contains("node \"y\" is reached from"));
    assert!(error.contains("give each branch its own nodes"));
}

#[test]
fn a_branch_that_jumps_past_the_join_is_refused() {
    let def = workflow("w")
        .parallel("fan", &["x"], Join::All)
        .next("after")
        .step("x")
        .next("after")
        .step("after")
        .build();
    let error = refused(&def);
    assert!(error.contains("the main path"));
    assert!(error.contains("branch 1 of parallel \"fan\""));
}

#[test]
fn a_branch_that_loops_back_to_its_parallel_is_refused() {
    let def = workflow("w")
        .parallel("fan", &["x"], Join::All)
        .step("x")
        .next("pick")
        .branch("pick", vec![(always(), "fan")], Some("done"))
        .step("done")
        .build();
    assert!(refused(&def).contains("node \"fan\" is reached from"));
}

#[test]
fn a_branch_that_loops_inside_itself_is_accepted() {
    let def = workflow("w")
        .parallel("fan", &["x", "y"], Join::All)
        .step("x")
        .next("again")
        .branch("again", vec![(always(), "x")], Some("last"))
        .step("last")
        .step("y")
        .build();
    check(&def).unwrap();
}

#[test]
fn a_branch_node_without_otherwise_is_refused() {
    let def = workflow("w")
        .branch("pick", vec![(always(), "a")], None)
        .step("a")
        .build();
    assert!(refused(&def).contains("has no otherwise"));
}

#[test]
fn a_branch_node_with_a_next_is_refused() {
    let def = workflow("w")
        .branch("pick", vec![(always(), "a")], Some("a"))
        .next("a")
        .step("a")
        .build();
    assert!(refused(&def).contains("remove next"));
}

#[test]
fn a_branch_node_without_cases_is_refused() {
    let def = workflow("w")
        .branch("pick", vec![], Some("a"))
        .step("a")
        .build();
    assert!(refused(&def).contains("has 0 cases"));
}

#[test]
fn a_condition_on_an_unknown_root_is_refused() {
    let wrong = Condition::Compare {
        path: "secrets.key".to_string(),
        op: Op::Eq,
        value: Value::Null,
    };
    let def = workflow("w")
        .branch("pick", vec![(wrong, "a")], Some("a"))
        .step("a")
        .build();
    assert!(refused(&def).contains("must start with input, steps or signals"));
}

#[test]
fn a_condition_too_large_is_refused_with_a_way_out() {
    let huge = Condition::All((0..300).map(|_| always()).collect());
    let def = workflow("w")
        .branch("pick", vec![(huge, "a")], Some("a"))
        .step("a")
        .build();
    assert!(refused(&def).contains("move the rule into a step"));
}

#[test]
fn an_until_path_on_an_unknown_root_is_refused() {
    let def = workflow("w")
        .until("when", At::Path("nowhere".to_string()))
        .build();
    assert!(refused(&def).contains("must start with input"));
}

#[test]
fn a_signal_without_a_name_is_refused() {
    let def = workflow("w").signal("wait", "", None).build();
    assert!(refused(&def).contains("is empty"));
}

#[test]
fn a_sub_of_version_zero_is_refused() {
    let def = workflow("w").sub("kid", "child", 0).build();
    assert!(refused(&def).contains("versions start at 1"));
}

#[test]
fn a_cycle_through_no_branch_is_refused_naming_a_node_on_it() {
    let def = workflow("w")
        .step("a")
        .next("b")
        .step("b")
        .next("a")
        .build();
    let error = refused(&def);
    assert!(error.contains("on a cycle that passes through no branch node"));
    assert!(error.contains("\"a\"") || error.contains("\"b\""));
}

#[test]
fn a_cycle_through_on_error_without_a_branch_is_refused() {
    let def = workflow("w")
        .step("a")
        .on_error("b")
        .step("b")
        .next("a")
        .build();
    assert!(refused(&def).contains("on a cycle"));
}

#[test]
fn a_cycle_through_a_branch_is_accepted() {
    let def = workflow("w")
        .step("a")
        .next("loop")
        .branch("loop", vec![(always(), "a")], Some("end"))
        .step("end")
        .build();
    check(&def).unwrap();
}

#[test]
fn every_kind_of_node_together_is_accepted() {
    let def = workflow("all")
        .step("a")
        .undo("u")
        .on_error("rescue")
        .next("fan")
        .parallel("fan", &["x", "y"], Join::Any)
        .next("nap")
        .step("x")
        .sub("y", "child", 1)
        .sleep("nap", 10)
        .next("when")
        .until("when", At::Time(5))
        .next("wait")
        .signal("wait", "go", Some(10))
        .next("pick")
        .branch("pick", vec![(always(), "end")], Some("end"))
        .step("end")
        .step("u")
        .step("rescue")
        .build();
    check(&def).unwrap();
    assert!(matches!(
        def.node("u").map(|node| &node.kind),
        Some(Kind::Step { .. })
    ));
}

#[test]
fn a_set_resolves_each_child_workflow_it_runs() {
    let parent = workflow("parent").sub("kid", "child", 2).build();
    let child = workflow("child").version(2).step("a").build();
    check_all(&[parent.clone(), child]).unwrap();
    let error = check_all(&[parent]).unwrap_err();
    assert!(
        error.contains("runs child version 2, which is not among the definitions; register it too")
    );
}

#[test]
fn a_set_refuses_one_version_given_twice() {
    let one = workflow("w").step("a").build();
    let error = check_all(&[one.clone(), one]).unwrap_err();
    assert!(error.contains("given twice"));
}

#[test]
fn a_set_names_the_workflow_whose_check_failed() {
    let broken = workflow("broken")
        .version(3)
        .step("a")
        .next("ghost")
        .build();
    let error = check_all(&[broken]).unwrap_err();
    assert!(error.starts_with("broken version 3:"));
}
