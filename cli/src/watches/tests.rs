use super::*;

pub(crate) fn polling() -> Watch {
    Watch {
        name: "datadog-sre".to_string(),
        folder: "/work".to_string(),
        prompt: "Investigate the alert.".to_string(),
        every: 15,
        paused: false,
        workflow: String::new(),
        cron: String::new(),
        digest: String::new(),
        trigger: Trigger::Poll(Poll {
            service: "datadog".to_string(),
            path: "/api/v1/monitor/search".to_string(),
            items: "monitors".to_string(),
            key: "id".to_string(),
            title: "name".to_string(),
        }),
    }
}

#[test]
fn a_watch_survives_being_written_and_read_back() {
    let watch = polling();
    assert_eq!(Watch::read(&watch.value()), Ok(watch.clone()));
    let clock = Watch {
        trigger: Trigger::Clock,
        paused: true,
        ..watch
    };
    assert_eq!(Watch::read(&clock.value()), Ok(clock));
    let heard = Watch {
        trigger: Trigger::Event(Listen {
            service: "pager".to_string(),
            event: "incident.created".to_string(),
            arguments: r#"{"severity":"P1"}"#.to_string(),
            push: true,
        }),
        ..polling()
    };
    assert_eq!(Watch::read(&heard.value()), Ok(heard));
    let hooked = Watch {
        every: 0,
        trigger: Trigger::Webhook(Hook {
            token: "t".repeat(TOKEN_CHARS),
            signature: None,
        }),
        ..polling()
    };
    assert_eq!(Watch::read(&hooked.value()), Ok(hooked));
}

#[test]
fn a_broken_watch_says_what_to_fix() {
    let read = |text: &str| Watch::read(&json::parse(text).unwrap()).unwrap_err();
    assert!(read(r#"{"name":"Bad Name"}"#).contains("lowercase letters"));
    assert!(read(r#"{"name":"a","folder":"work"}"#).contains("full path"));
    assert!(read(r#"{"name":"a","folder":"/w","prompt":" "}"#).contains("prompt"));
    let every = r#"{"name":"a","folder":"/w","prompt":"p","every":0.5}"#;
    assert!(read(every).contains("whole number of minutes"));
    let kind = r#"{"name":"a","folder":"/w","prompt":"p","every":5,"trigger":{"kind":"x"}}"#;
    assert!(read(kind).contains("use `clock`, `poll`, `event` or `webhook`"));
    let event = r#"{"name":"a","folder":"/w","prompt":"p","every":5,"trigger":{"kind":"event","service":"pager"}}"#;
    assert!(read(event).contains("`event`, the name"));
    let listed = r#"{"name":"a","folder":"/w","prompt":"p","every":5,"trigger":{"kind":"event","service":"p","event":"e","arguments":[1]}}"#;
    assert!(read(listed).contains("JSON object"));
    let path = r#"{"name":"a","folder":"/w","prompt":"p","every":5,
            "trigger":{"kind":"poll","service":"datadog","path":"https://x"}}"#;
    assert!(read(path).contains("starting with /"));
}

#[test]
fn names_are_plain_and_short() {
    assert!(named("datadog-sre").is_ok());
    for bad in ["", "-x", "a/b", "A", "a b", &"a".repeat(41)] {
        assert!(named(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_watch_may_start_a_workflow_on_a_cron_instead_of_a_prompt() {
    let watch = Watch {
        prompt: String::new(),
        every: 0,
        trigger: Trigger::Clock,
        workflow: "release".to_string(),
        cron: "0 9 * * 1-5".to_string(),
        digest: "d1".to_string(),
        ..polling()
    };
    assert_eq!(Watch::read(&watch.value()), Ok(watch.clone()));
    let neither = Watch {
        workflow: String::new(),
        ..watch.clone()
    };
    assert!(
        Watch::read(&neither.value())
            .unwrap_err()
            .contains("or the workflow")
    );
    let polled = Watch {
        cron: "0 9 * * *".to_string(),
        ..polling()
    };
    let mut value = polled.value();
    if let Value::Object(fields) = &mut value {
        let trigger = fields.iter_mut().find(|(key, _)| key == "trigger");
        if let Some((_, Value::Object(trigger))) = trigger {
            trigger.push(("cron".to_string(), Value::String("0 9 * * *".to_string())));
        }
    }
    assert!(Watch::read(&value).unwrap_err().contains("not a clock"));
}

#[test]
fn resuming_a_paused_watch_approves_the_workflow_as_its_next_run_finds_it() {
    let mut watch = Watch {
        workflow: "release".to_string(),
        digest: "d1".to_string(),
        ..polling()
    };
    watch.toggle();
    assert_eq!((watch.paused, watch.digest.as_str()), (true, "d1"));
    watch.toggle();
    assert_eq!((watch.paused, watch.digest.as_str()), (false, ""));
}
