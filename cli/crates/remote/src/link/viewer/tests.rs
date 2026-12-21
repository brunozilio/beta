use super::*;

#[test]
fn a_listing_reads_each_live_session_and_then_the_ended_ones() {
    let value = json::parse(
            r#"{"type":"sessions","sessions":[{"id":"s1","title":"API errors","workspace":"/w","state":"waiting","origin":"phone","said":"Which env?","outcome":"needs input","touched":5}],"ended":[{"id":"s0","title":"Old","workspace":"/w","said":"Fixed it","outcome":"completed","at":3}]}"#,
        )
        .unwrap();
    assert_eq!(
        listed(&value),
        vec![
            Listed {
                id: "s1".into(),
                title: "API errors".into(),
                workspace: "/w".into(),
                state: "waiting".into(),
                origin: "phone".into(),
                said: "Which env?".into(),
                outcome: "needs input".into(),
                touched: 5,
                ended: false,
                held: false,
            },
            Listed {
                id: "s0".into(),
                title: "Old".into(),
                workspace: "/w".into(),
                state: "ended".into(),
                said: "Fixed it".into(),
                outcome: "completed".into(),
                touched: 3,
                ended: true,
                held: false,
                ..Listed::default()
            },
        ]
    );
    assert!(listed(&Value::Null).is_empty());
}

#[test]
fn a_start_carries_the_environment_as_text_variables() {
    let pairs = vec![("PATH".to_string(), "/bin".to_string())];
    assert_eq!(carried(&pairs).to_json(), r#"{"PATH":"/bin"}"#);
    assert_eq!(carried(&[]).to_json(), "{}");
}

struct Nowhere;

impl Route for Nowhere {
    fn send(&self, _text: &str) -> std::io::Result<()> {
        Ok(())
    }

    fn close(&self) {}
}

#[test]
fn a_viewer_hears_the_voice_and_what_it_says_only_for_its_open_session() {
    let lines = concat!(
        r#"{"type":"voice","session":"s1","name":"pm_santa"}"#,
        "\n",
        r#"{"type":"spoken","session":"s2","kind":"text","text":"no"}"#,
        "\n",
        r#"{"type":"spoken","session":"s1","kind":"text","text":"Oi."}"#,
        "\n"
    );
    let mut viewer = Viewer::over(Box::new(Nowhere), BufReader::new(lines.as_bytes()));
    viewer.open("s1", (80, 24), &Seat::default()).unwrap();
    let wait = Duration::from_secs(2);
    assert_eq!(viewer.next(wait), Seen::Voice("pm_santa".into()));
    assert_eq!(viewer.next(wait), Seen::Quiet);
    let spoken = Seen::Spoken {
        kind: "text".into(),
        text: "Oi.".into(),
    };
    assert_eq!(viewer.next(wait), spoken);
}

#[test]
fn a_viewer_hears_a_question_for_its_session_and_when_it_is_taken_back() {
    let lines = concat!(
        r#"{"type":"ask","session":"s1","id":4,"method":"GET","path":"/v1/models","body":""}"#,
        "\n",
        r#"{"type":"unask","session":"s1","id":4}"#,
        "\n"
    );
    let mut viewer = Viewer::over(Box::new(Nowhere), BufReader::new(lines.as_bytes()));
    viewer.open("s1", (80, 24), &Seat::default()).unwrap();
    let wait = Duration::from_secs(2);
    let Seen::Ask(asked) = viewer.next(wait) else {
        panic!("no question");
    };
    assert_eq!((asked.id, asked.path.as_str()), (4, "/v1/models"));
    assert_eq!(viewer.next(wait), Seen::Unask(4));
}
