use super::*;
use crate::lanes::tests::{at, crowded, emptied};

struct Task {
    folder: Scratch,
    board: Arc<Board>,
    id: String,
}

impl Task {
    fn delivered(name: &str) -> Task {
        let Bench { folder, board } = bench(name);
        let id = built(&folder, &board);
        finishes(&board, &id);
        Task { folder, board, id }
    }

    fn told(&self, words: &str) {
        let line = format!("POST /api/cards/{}/message", self.id);
        let body = format!(r#"{{"text":"{words}"}}"#);
        let (status, told) = call(&self.board, &admin(), (&line, &body));
        assert_eq!(status, 200, "{}", told.to_json());
    }

    fn moved(&self, column: &str) {
        self.board.flow.move_to(&self.id, column).unwrap();
    }

    fn card(&self) -> crate::card::Card {
        self.board.flow.card(&self.id).unwrap()
    }

    fn reaches(&self, column: &str, state: &str) {
        until(&self.board, &self.id, |card| {
            text(card, "column") == column && text(card, "state") == state
        });
        waited(|| self.board.working() == 0);
        assert!(self.card().is("column", column));
    }

    fn reaches_while_running(&self, column: &str) {
        until(&self.board, &self.id, |card| {
            text(card, "column") == column && text(card, "state") == "running"
        });
    }

    fn edits(&self) {
        let trees = crate::tasks::trees_of(&self.card());
        let file = crate::tasks::path_of(&trees[0]).join("a.ts");
        fs::write(file, "three\n").unwrap();
    }

    fn released(&self) {
        self.folder.write("log.go", "");
    }

    fn held(&self) {
        fs::remove_file(self.folder.0.join("log.go")).unwrap();
    }
}

#[test]
fn a_task_in_review_is_in_build_while_its_agent_works_and_then_goes_back() {
    let task = Task::delivered("reworked-review");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.released();
    task.reaches("review", "idle");
}

#[test]
fn a_turn_that_fails_stays_in_build_until_one_goes_well() {
    let task = Task::delivered("reworked-failed");
    task.told("stumble");
    task.reaches("working", "failed");
    task.told("go on");
    task.reaches("review", "idle");
}

#[test]
fn a_done_task_returns_to_done_unless_its_unmerged_code_changed() {
    let task = Task::delivered("reworked-done");
    task.moved("done");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.released();
    task.reaches("done", "idle");
    task.held();
    task.told("dawdle");
    task.reaches_while_running("working");
    task.edits();
    task.released();
    task.reaches("review", "idle");
}

#[test]
fn a_task_merged_while_its_agent_works_returns_to_done_whatever_changed() {
    let task = Task::delivered("reworked-merged");
    task.moved("done");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.board.flow.store.change(&task.id, |card| {
        let mut trees = crate::tasks::trees_of(card);
        let mut pull = trees[0].get("pull").unwrap().clone();
        crate::value::set(&mut pull, "state", crate::value::string("MERGED"));
        crate::value::set(&mut trees[0], "pull", pull.clone());
        card.set("trees", Value::Array(trees));
        card.set("pull", pull);
    });
    task.folder.write("log.state", "MERGED");
    task.edits();
    task.released();
    task.reaches("done", "idle");
}

#[test]
fn a_message_queued_meanwhile_is_worked_on_before_the_task_goes_back() {
    let task = Task::delivered("reworked-queued");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.told("go on");
    task.released();
    task.reaches("review", "idle");
    assert!(task.folder.read("log").contains("go on"));
}

#[test]
fn a_command_queued_meanwhile_does_not_keep_the_task_in_build() {
    let task = Task::delivered("reworked-queued-command");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.told("/model b:two");
    task.released();
    task.reaches("review", "idle");
    assert!(task.folder.read("log").contains("/model b:two"));
}

#[test]
fn a_queued_command_that_fails_does_not_keep_the_task_in_build() {
    let task = Task::delivered("reworked-queued-failure");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.told("/stumble");
    task.released();
    task.reaches("review", "idle");
    assert!(task.folder.read("log").contains("/stumble"));
}

#[test]
fn a_command_after_a_failed_turn_leaves_the_task_in_build() {
    let task = Task::delivered("reworked-failed-command");
    task.told("stumble");
    task.reaches("working", "failed");
    task.told("/model b:two");
    task.reaches("working", "idle");
}

#[test]
fn a_background_agent_that_changes_a_done_task_with_no_pull_request_takes_it_to_review() {
    let Bench { folder, board } = bench("reworked-carried-done");
    let id = built(&folder, &board);
    board
        .flow
        .store
        .change(&id, |card| card.say("column", "done"));
    let task = Task { folder, board, id };
    task.told("/reawaken");
    task.reaches_while_running("working");
    task.edits();
    task.released();
    task.reaches("review", "idle");
}

#[test]
fn a_background_agent_that_fails_leaves_the_task_in_build() {
    let task = Task::delivered("reworked-carried-failed");
    task.told("/collapse");
    task.reaches("working", "failed");
}

#[test]
fn a_late_end_of_the_turn_before_does_not_return_a_failed_background_agent() {
    let task = Task::delivered("reworked-carried-late");
    task.told("/collapse");
    task.reaches("working", "failed");
    crate::rework::worked(&task.board.flow.store, &task.id, true);
    let failed = crate::runner::Ended {
        folded: Default::default(),
        ok: false,
        line: crate::agents::CARRIED.to_string(),
    };
    task.board.flow.finished(&task.id, &failed).unwrap();
    assert!(task.card().is("column", "working"));
}

#[test]
fn a_task_stopped_by_the_person_stays_in_build_until_a_later_turn_goes_well() {
    let task = Task::delivered("reworked-stopped");
    task.told("dawdle");
    task.reaches_while_running("working");
    assert!(task.board.flow.stopped(&task.id));
    task.released();
    task.reaches("working", "idle");
    std::thread::sleep(Duration::from_millis(300));
    assert!(task.card().is("column", "working"));
    task.told("go on");
    task.reaches("review", "idle");
}

#[test]
fn a_message_sent_now_right_after_a_stop_is_still_delivered() {
    let task = Task::delivered("reworked-stopped-now");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.told("go on");
    assert!(task.board.flow.stopped(&task.id));
    let items = crate::value::list(&task.card().0, crate::queue::QUEUED).to_vec();
    let item = text(&items[0], "id");
    let line = format!("POST /api/cards/{}/queued", task.id);
    let body = format!(r#"{{"item":"{item}"}}"#);
    let (status, told) = call(&task.board, &admin(), (&line, &body));
    assert_eq!(status, 200, "{}", told.to_json());
    task.released();
    task.reaches("review", "idle");
    assert!(task.folder.read("log").contains("go on"));
}

#[test]
fn a_command_sent_now_leaves_the_interrupted_task_in_build() {
    let task = Task::delivered("reworked-command-now");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.told("/model b:two");
    let items = crate::value::list(&task.card().0, crate::queue::QUEUED).to_vec();
    let item = text(&items[0], "id");
    let line = format!("POST /api/cards/{}/queued", task.id);
    let body = format!(r#"{{"item":"{item}"}}"#);
    let (status, told) = call(&task.board, &admin(), (&line, &body));
    assert_eq!(status, 200, "{}", told.to_json());
    task.released();
    waited(|| task.folder.read("log").contains("/model b:two"));
    task.reaches("working", "idle");
    std::thread::sleep(Duration::from_millis(300));
    assert!(task.card().is("column", "working"));
}

#[test]
fn a_stopped_agent_that_is_cut_off_leaves_the_task_where_it_was() {
    let task = Task::delivered("reworked-stopped-halted");
    task.told("dawdle");
    task.reaches_while_running("working");
    assert!(task.board.flow.stopped(&task.id));
    task.released();
    task.reaches("working", "idle");
    task.board.flow.runner.halt(&task.id);
    assert!(task.card().is("column", "review"));
}

#[test]
fn a_plan_built_after_a_stop_takes_the_task_back_to_review() {
    let task = Task::delivered("reworked-stopped-built");
    task.told("dawdle");
    task.reaches_while_running("working");
    assert!(task.board.flow.stopped(&task.id));
    task.released();
    task.reaches("working", "idle");
    task.board.flow.build(&task.id, |_| {});
    task.reaches("review", "idle");
}

#[test]
fn a_reopened_task_whose_new_code_was_taken_on_stays_done_after_a_question() {
    let task = Task::delivered("reworked-revived");
    task.moved("done");
    task.board
        .flow
        .store
        .change(&task.id, |card| card.set("revived", Value::Bool(true)));
    task.told("dawdle");
    task.reaches_while_running("working");
    task.edits();
    task.released();
    task.reaches("review", "idle");
    assert_eq!(task.card().0.get("revived"), Some(&Value::Null));
}

#[test]
fn a_command_moves_nothing() {
    let task = Task::delivered("reworked-command");
    task.told("/dawdle");
    task.reaches_while_running("review");
    task.released();
    task.reaches("review", "idle");
}

#[test]
fn a_task_dragged_while_it_works_stays_where_it_was_put() {
    let task = Task::delivered("reworked-dragged");
    task.moved("done");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.moved("review");
    task.released();
    task.reaches("review", "idle");
}

#[test]
fn an_agent_cut_off_leaves_the_task_where_it_was() {
    let task = Task::delivered("reworked-halted");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.board.flow.runner.halt(&task.id);
    assert!(task.card().is("column", "review"));
}

#[test]
fn an_agent_cut_off_after_changing_code_leaves_a_done_task_in_done() {
    let task = Task::delivered("reworked-halted-done");
    task.moved("done");
    task.told("dawdle");
    task.reaches_while_running("working");
    task.edits();
    task.board.flow.runner.halt(&task.id);
    assert!(task.card().is("column", "done"));
}

#[test]
fn a_failed_agent_that_is_cut_off_leaves_the_task_where_it_was() {
    let task = Task::delivered("reworked-halted-failed");
    task.told("stumble");
    task.reaches("working", "failed");
    task.board.flow.runner.halt(&task.id);
    assert!(task.card().is("column", "review"));
}

#[test]
fn a_message_waiting_for_a_place_survives_a_background_agent_resuming() {
    let task = Task::delivered("reworked-carried-lane");
    let flow = &task.board.flow;
    flow.store.change(&task.id, |card| {
        let held = vec![
            ("name", crate::value::string("working")),
            ("text", crate::value::string("go on")),
        ];
        card.set("lane", crate::value::object(held));
    });
    crate::rework::departs(&flow.store, &flow.programs, &task.id);
    flow.carried(&task.id).unwrap();
    let card = task.card();
    assert!(card.is("column", "working") && crate::lanes::queued(&card));
}

#[test]
fn a_message_with_build_full_takes_the_task_to_build_in_the_queue_and_then_back() {
    let task = Task::delivered("reworked-full");
    let holder = crowded(&task.board);
    task.told("dawdle");
    let card = task.card();
    assert!(card.is("column", "working") && at(1)(&card.0));
    emptied(&task.board, &holder);
    task.reaches_while_running("working");
    task.released();
    task.reaches("review", "idle");
}

#[test]
fn a_task_left_in_review_with_its_message_in_the_queue_goes_to_build_by_itself() {
    let task = Task::delivered("reworked-full-before");
    crowded(&task.board);
    task.board.flow.store.change(&task.id, |card| {
        let held = r#"{"kind":"say","text":"go on","name":"working","at":1}"#;
        card.set("lane", parsed(held));
    });
    until(&task.board, &task.id, |card| {
        text(card, "column") == "working" && at(1)(card)
    });
}

#[test]
fn a_done_task_that_waited_for_a_place_returns_to_done_unless_its_code_changed() {
    let task = Task::delivered("reworked-full-done");
    task.moved("done");
    let holder = crowded(&task.board);
    task.told("dawdle");
    assert!(task.card().is("column", "working"));
    emptied(&task.board, &holder);
    task.reaches_while_running("working");
    task.released();
    task.reaches("done", "idle");
    task.held();
    let holder = crowded(&task.board);
    task.told("dawdle");
    emptied(&task.board, &holder);
    task.reaches_while_running("working");
    task.edits();
    task.released();
    task.reaches("review", "idle");
}

#[test]
fn a_command_that_waits_for_a_place_moves_nothing() {
    let task = Task::delivered("reworked-full-command");
    let holder = crowded(&task.board);
    task.told("/model b:two");
    let card = task.card();
    assert!(card.is("column", "review") && at(1)(&card.0));
    emptied(&task.board, &holder);
    waited(|| task.folder.read("log").contains("/model b:two"));
    task.reaches("review", "idle");
}

#[test]
fn a_message_sent_while_the_pull_request_opens_moves_the_task_only_after_it() {
    let task = Task::delivered("reworked-full-opening");
    let flow = &task.board.flow;
    let holder = crowded(&task.board);
    let claim = flow.store.change(&task.id, crate::due::claimed);
    task.told("go on");
    flow.admits();
    let card = task.card();
    assert!(card.is("column", "review") && crate::lanes::queued(&card));
    flow.paid(&task.id, &claim.flatten().unwrap());
    let card = task.card();
    assert!(card.is("column", "working") && at(1)(&card.0));
    emptied(&task.board, &holder);
    task.reaches("review", "idle");
    assert!(task.folder.read("log").contains("go on"));
}

#[test]
fn a_pull_request_asked_for_while_a_message_waits_keeps_the_message_in_the_queue() {
    let Bench { folder, board } = bench("reworked-full-asked");
    let id = built(&folder, &board);
    let task = Task { folder, board, id };
    let holder = crowded(&task.board);
    task.told("go on");
    let line = format!("POST /api/cards/{}/deliver", task.id);
    let (status, told) = call(&task.board, &admin(), (&line, "{}"));
    assert_eq!(status, 200, "{}", told.to_json());
    assert!(task.folder.read("log").contains("gh pr create"));
    let card = task.card();
    assert!(card.is("column", "working") && crate::lanes::queued(&card));
    emptied(&task.board, &holder);
    task.reaches("review", "idle");
    assert!(task.folder.read("log").contains("go on"));
}

#[test]
fn a_task_stopped_in_the_queue_goes_back_and_retry_says_its_message() {
    let task = Task::delivered("reworked-full-stopped");
    let holder = crowded(&task.board);
    task.told("go on");
    assert!(task.board.flow.stopped(&task.id));
    let card = task.card();
    assert!(card.is("column", "review") && card.is("state", "failed"));
    assert!(!crate::lanes::queued(&card) && crate::starting::unheard(&card));
    emptied(&task.board, &holder);
    let line = format!("POST /api/cards/{}/start", task.id);
    assert_eq!(call(&task.board, &admin(), (&line, "{}")).0, 200);
    task.reaches("review", "idle");
    assert!(task.folder.read("log").contains("go on"));
}

#[test]
fn a_background_agent_that_resumes_takes_the_task_to_build_and_back() {
    let task = Task::delivered("reworked-carried");
    task.told("/reawaken");
    task.reaches_while_running("working");
    task.released();
    task.reaches("review", "idle");
}

impl Task {
    fn paused(&self, on: bool) {
        let body = format!(r#"{{"lane":"working","paused":{on}}}"#);
        let line = "PUT /api/server/queue";
        assert_eq!(call(&self.board, &admin(), (line, &body)).0, 200);
    }

    fn waits_in(&self, column: &str) {
        let card = self.card();
        assert!(crate::lanes::queued(&card) && card.is("state", "idle"));
        assert_eq!(card.text("column"), column);
    }
}

#[test]
fn a_message_that_waits_in_the_queue_already_shows_the_task_in_build() {
    let task = Task::delivered("reworked-line");
    for column in ["review", "done"] {
        task.moved(column);
        task.paused(true);
        task.told("go on");
        task.waits_in("working");
        task.paused(false);
        task.reaches(column, "idle");
        assert!(!crate::lanes::queued(&task.card()));
    }
    assert_eq!(task.folder.read("log").matches("go on").count(), 2);
}

#[test]
fn a_message_taken_out_of_the_queue_puts_the_task_back_where_it_was() {
    let task = Task::delivered("reworked-line-left");
    for column in ["review", "done"] {
        task.moved(column);
        task.paused(true);
        task.told("go on");
        task.waits_in("working");
        assert!(task.board.flow.stopped(&task.id));
        let card = task.card();
        assert!(card.is("column", column) && !crate::lanes::queued(&card));
        task.paused(false);
    }
}

#[test]
fn a_task_whose_turn_failed_stays_in_build_when_its_next_message_leaves_the_queue() {
    let task = Task::delivered("reworked-line-failed");
    task.told("stumble");
    task.reaches("working", "failed");
    task.paused(true);
    task.told("go on");
    task.waits_in("working");
    assert!(task.board.flow.stopped(&task.id));
    assert!(task.card().is("column", "working"));
}

#[test]
fn a_message_in_the_queue_is_heard_even_when_the_pull_request_is_merged_meanwhile() {
    let task = Task::delivered("reworked-line-merged");
    task.paused(true);
    task.told("go on");
    task.folder.write("log.state", "MERGED");
    task.board.flow.delivery.refresh(&task.board.flow);
    task.waits_in("working");
    let pull = task.card().0.get("pull").cloned().unwrap();
    assert_eq!(text(&pull, "state"), "MERGED");
    task.paused(false);
    waited(|| task.folder.read("log").contains("go on") && task.board.working() == 0);
    assert!(!crate::lanes::queued(&task.card()));
    task.board.flow.delivery.refresh(&task.board.flow);
    waited(|| task.card().is("column", "done"));
}

#[test]
fn a_command_that_waits_in_the_queue_moves_nothing() {
    let task = Task::delivered("reworked-line-command");
    task.paused(true);
    task.told("/model b:two");
    task.waits_in("review");
}
