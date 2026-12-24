use super::super::shelf::Shelf;
use super::super::ties::Ties;
use super::*;
use crate::testing::{Scratch, card, parsed};
use crate::value::list;
use std::path::Path;

const USED: &str = r#"{"model":"a:m","at":1000,"input":10,"cache_read":80,"cache_write":10,"output":50,"part":"main"}
{"model":"a:m","at":1100,"input":100,"output":7,"part":"aside"}
{"model":"a:m","at":1200,"input":1,"cache_read":0,"output":1,"part":"compact"}
{"model":"a:m","at":1300,"input":1,"cache_read":0,"output":1,"part":"compact"}
{"record":"helper","at":1400,"calls":4,"errors":1,"memory_reads":2,"memory_writes":0,"blocked":[["store",1]]}
"#;

const ITEMS: &str = r#"[
{"kind":"text","text":"twelve bytes","at":1000},
{"kind":"tool","name":"Read","input":{"file_path":"/w/.agents/memory/a.md"},"status":"done","at":1000},
{"kind":"tool","name":"Bash","input":{},"status":"failed","output":"exit 1","at":1000},
{"kind":"tool","name":"Edit","input":{},"status":"failed","output":"blocked by the worktree guardrail: no","at":1000},
{"kind":"tool","name":"Bash","input":{},"status":"failed","output":"the person declined","at":1000},
{"kind":"ask","ask":"permission","status":"answered","by":{"id":"ana"},"at":1000},
{"kind":"result","text":"done","at":1000},
{"kind":"ask","ask":"question","status":"expired","at":1000},
{"kind":"error","text":"stopped","at":1000},
{"kind":"pull","event":"opened","url":"u","at":1000},
{"kind":"pull","event":"merged","url":"u","at":4000}]"#;

fn worked(squad: &str, query: &str) -> Value {
    let folder = Scratch::new(&format!("work-{squad}-{}", query.len()));
    folder.write("sessions/s-1.usage", USED);
    let cards = [
        card(&format!(
            r#"{{"id":"a","project":"pay","session":"s-1","items":{ITEMS}}}"#
        )),
        card(
            r#"{"id":"b","project":"shop","pull":{"url":"c","state":"CLOSED"},"items":[{"kind":"result","at":1000},{"kind":"pull","event":"opened","url":"c","at":1000}]}"#,
        ),
    ];
    let ties = Ties::new(&cards, &[], (Path::new("/h"), Path::new("/t")));
    let filter = Filter::asked(&format!("squad={squad}&{query}")).unwrap();
    Shelf::default().read(&folder.0.join("sessions"), |held| {
        Worked::of(&cards, (held, &ties), &filter).value()
    })
}

fn told(value: &Value, names: &[&str]) -> Vec<f64> {
    let each = |name: &&str| value.get(name).and_then(Value::as_f64).unwrap();
    names.iter().map(each).collect()
}

#[test]
fn the_work_of_a_squad_adds_up_its_tasks_and_the_sessions_they_used() {
    let found = worked("pay", "");
    let total = found.get("total").unwrap();
    let agent = ["tasks", "turns", "touched", "steps", "compactions"];
    assert_eq!(told(total, &agent), [1.0, 2.0, 1.0, 1.0, 1.0]);
    let tools = ["calls", "errors", "blocked", "reads", "writes"];
    assert_eq!(told(total, &tools), [8.0, 2.0, 2.0, 3.0, 0.0]);
    let tokens = ["prompt", "cacheable", "cached", "output"];
    assert_eq!(told(total, &tokens), [202.0, 102.0, 80.0, 59.0]);
    let reasoning = told(total, &["reasoning"])[0];
    assert!(reasoning > 0.0 && reasoning < 50.0, "{reasoning}");
    assert_eq!(
        told(total, &["opened", "merged", "closed"]),
        [1.0, 1.0, 0.0]
    );
    assert_eq!(list(total, "reviews"), [Value::Number(3000.0)]);
    let stops = parsed(r#"{"error":0,"interrupted":1,"question":1,"permission":1}"#);
    assert_eq!(total.get("stops"), Some(&stops));
}

#[test]
fn a_bar_holds_only_its_own_time_and_no_squad_means_every_task() {
    let found = worked("", "since=2000&edges=0,2000,5000");
    let total = found.get("total").unwrap();
    assert_eq!(told(total, &["tasks", "turns", "merged"]), [1.0, 0.0, 1.0]);
    let bars = list(&found, "bars");
    let each = |bar: &Value| told(bar, &["tasks", "turns", "merged"]);
    assert_eq!(
        bars.iter().map(each).collect::<Vec<_>>(),
        [[2.0, 3.0, 0.0], [1.0, 0.0, 1.0]]
    );
}

#[test]
fn a_pull_request_closed_with_no_merge_counts_where_it_was_opened() {
    let found = worked("shop", "until=2000");
    let total = found.get("total").unwrap();
    assert_eq!(
        told(total, &["opened", "merged", "closed"]),
        [1.0, 0.0, 1.0]
    );
}
