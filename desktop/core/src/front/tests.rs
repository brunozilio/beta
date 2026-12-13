use super::*;
use std::sync::mpsc::Receiver;
use std::thread;

fn front() -> (Arc<DesktopFront>, Receiver<Update>) {
    let (out, updates) = channel();
    let front = DesktopFront::new(out, Arc::new(|| {}), Arc::new(AtomicBool::new(false)));
    (Arc::new(front), updates)
}

#[test]
fn an_approval_blocks_until_the_window_answers() {
    let (front, updates) = front();
    let engine = Arc::clone(&front);
    let waiting = thread::spawn(move || {
        let args = json::Value::Null;
        let request = Request {
            tool: "Bash",
            args: &args,
            preview: Some("rm -r target"),
            warning: None,
        };
        engine.approve(&request)
    });
    let Ok(Update::Pending(Pending::Approve { preview, reply, .. })) = updates.recv() else {
        unreachable!("no approval reached the window");
    };
    assert_eq!(preview.as_deref(), Some("rm -r target"));
    let _ = reply.send(Answer::Always);
    assert_eq!(waiting.join().ok(), Some(Answer::Always));
}

#[test]
fn a_closed_window_refuses_instead_of_hanging() {
    let (front, updates) = front();
    drop(updates);
    let verdict = front.review("plano");
    assert_eq!(verdict, Verdict::Dismissed);
}

#[test]
fn questions_come_back_with_the_choices_made() {
    let (front, updates) = front();
    let engine = Arc::clone(&front);
    let waiting = thread::spawn(move || {
        let choices = vec![("A".to_string(), String::new())];
        engine.ask(&[Question {
            header: "H",
            text: "?",
            choices: &choices,
            multi: false,
        }])
    });
    if let Ok(Update::Pending(Pending::Ask { questions, reply })) = updates.recv() {
        assert_eq!(questions.len(), 1);
        let _ = reply.send(Some(vec![vec!["A".to_string()]]));
    }
    assert_eq!(
        waiting.join().ok().flatten(),
        Some(vec![vec!["A".to_string()]])
    );
}

#[test]
fn a_new_turn_clears_the_stop() {
    let (front, _updates) = front();
    front.stop.store(true, Ordering::SeqCst);
    assert!(front.cancelled());
    cli::embed::Surface::turned(front.as_ref(), true);
    assert!(!front.cancelled());
}
