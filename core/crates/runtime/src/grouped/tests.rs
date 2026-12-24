use super::{in_turns, partition};
use json::Value;
use json::schema::Schema;
use sdk::{Tool, ToolCtx};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Named {
    name: &'static str,
    turns: bool,
    looked: AtomicUsize,
}

impl Tool for Named {
    fn name(&self) -> &'static str {
        self.looked.fetch_add(1, Ordering::SeqCst);
        self.name
    }

    fn description(&self) -> &'static str {
        "Does nothing"
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn one_at_a_time(&self) -> bool {
        self.looked.fetch_add(1, Ordering::SeqCst);
        self.turns
    }

    fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        Ok(String::new())
    }
}

fn named(name: &'static str, turns: bool) -> Named {
    Named {
        name,
        turns,
        looked: AtomicUsize::new(0),
    }
}

#[test]
fn groups_are_a_partition_only_when_each_call_shows_once() {
    assert!(partition(&[vec![2, 0], vec![1]], 3));
    assert!(!partition(&[vec![0, 1]], 3));
    assert!(!partition(&[vec![0, 1], vec![1, 2]], 3));
    assert!(!partition(&[vec![0, 1, 2, 3]], 3));
}

#[test]
fn calls_of_a_tool_that_takes_turns_keep_their_order_and_the_others_their_place() {
    let (draw, pick, read) = (
        named("draw", true),
        named("pick", true),
        named("read", false),
    );
    let tools: [Option<&dyn Tool>; 6] = [
        Some(&draw),
        Some(&read),
        Some(&draw),
        Some(&pick),
        Some(&pick),
        None,
    ];
    for (given, wanted) in [
        (
            vec![vec![0, 1, 2, 3, 4, 5]],
            vec![vec![0, 1, 3, 5], vec![2, 4]],
        ),
        (
            vec![vec![5, 4, 3, 2, 1, 0]],
            vec![vec![5, 3, 0, 1], vec![4, 2]],
        ),
        (
            vec![vec![2, 1], vec![4, 0], vec![5, 3]],
            vec![vec![0, 1], vec![3, 2], vec![5, 4]],
        ),
    ] {
        assert_eq!(in_turns(given.clone(), &tools), wanted, "{given:?}");
    }
}

#[test]
fn groups_with_no_tool_that_takes_turns_come_back_untouched() {
    let read = named("read", false);
    let tools: [Option<&dyn Tool>; 3] = [Some(&read), None, Some(&read)];
    let given = vec![vec![2, 0], vec![1]];
    let kept: Vec<*const usize> = given.iter().map(|group| group.as_ptr()).collect();
    let split = in_turns(given, &tools);
    assert_eq!(split, [vec![2, 0], vec![1]]);
    let now: Vec<*const usize> = split.iter().map(|group| group.as_ptr()).collect();
    assert_eq!(now, kept);
}

#[test]
fn a_large_group_looks_at_each_call_a_fixed_number_of_times() {
    let count = 200;
    for turns in [false, true] {
        let tool = named("many", turns);
        let tools: Vec<Option<&dyn Tool>> = (0..count).map(|_| Some(&tool as &dyn Tool)).collect();
        let split = in_turns(vec![(0..count).collect()], &tools);
        assert_eq!(split.len(), if turns { count } else { 1 });
        let looked = tool.looked.load(Ordering::SeqCst);
        assert!(looked <= 4 * count, "{looked}");
    }
}
