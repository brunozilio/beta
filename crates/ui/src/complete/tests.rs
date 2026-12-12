use super::*;

fn entry(name: &str) -> MenuEntry {
    MenuEntry {
        name: name.to_string(),
        description: String::new(),
    }
}

fn names(completion: &Completion) -> Vec<&str> {
    completion.entries.iter().map(|e| e.name.as_str()).collect()
}

fn sources<'a>(
    commands: &'a [MenuEntry],
    arguments: &'a [(String, Vec<MenuEntry>)],
    known: &'a Known,
) -> Sources<'a> {
    Sources {
        commands,
        arguments,
        known,
        symbols: &none,
    }
}

fn none(_: &str) -> Vec<String> {
    Vec::new()
}

fn declared(path: &str) -> Vec<String> {
    match path {
        "src/main.rs" => vec!["main".to_string(), "parse_args".to_string()],
        _ => Vec::new(),
    }
}

fn known(files: &[&str]) -> Known {
    let mut known = Known::default();
    known.set_files(files.iter().map(|path| path.to_string()).collect());
    known
}

#[test]
fn slash_completes_command_names() {
    let commands = [entry("model"), entry("memory")];
    let found = complete(&Line::of("/mo"), &sources(&commands, &[], &known(&[]))).unwrap();
    assert_eq!(names(&found), vec!["/model"]);
    assert_eq!(found.kind, Kind::Command);
    let line = apply(&Line::of("/mo"), &found, &found.entries[0]);
    assert_eq!(line, Line::of("/model "));
}

#[test]
fn command_arguments_complete_after_the_space() {
    let arguments = [(
        "model".to_string(),
        vec![entry("granite4"), entry("qwen3"), entry("qwen3-coder")],
    )];
    let none = known(&[]);
    let source = sources(&[], &arguments, &none);
    let found = complete(&Line::of("/model qw"), &source).unwrap();
    assert_eq!(names(&found), vec!["qwen3", "qwen3-coder"]);
    assert_eq!(found.kind, Kind::Argument);
    let line = apply(&Line::of("/model qw"), &found, &found.entries[1]);
    assert_eq!(line.text, "/model qwen3-coder ");
    assert!(complete(&Line::of("/model qwen3 x"), &source).is_none());
    let levels = [("effort".to_string(), vec![entry("default"), entry("low")])];
    let found = complete(&Line::of("/effort l"), &sources(&[], &levels, &none)).unwrap();
    assert_eq!(names(&found), vec!["low", "default"]);
    assert!(complete(&Line::of("/effort x"), &source).is_none());
}

#[test]
fn hash_completes_files_with_name_matches_first() {
    let files = known(&[
        "src/lib.rs",
        "docs/calib.md",
        "crates/ui/src/lib.rs",
        "README.md",
    ]);
    let source = sources(&[], &[], &files);
    let found = complete(&Line::of("read #lib"), &source).unwrap();
    assert_eq!(
        names(&found),
        vec!["#src/lib.rs", "#crates/ui/src/lib.rs", "#docs/calib.md"]
    );
    let line = apply(&Line::of("read #lib"), &found, &found.entries[0]);
    assert_eq!(line.text, "read #src/lib.rs ");
    assert!(complete(&Line::of("issue #zzz"), &source).is_none());
    assert!(complete(&Line::of("@lib"), &source).is_none());
}

#[test]
fn hash_lists_the_root_and_the_right_arrow_opens_a_folder_while_enter_picks_it() {
    let mut known = known(&["src/main.rs", "src/ui/view.rs", "tests/a.rs", "Makefile"]);
    known.agents = vec![entry("explore")];
    let source = sources(&[], &[], &known);
    let found = complete(&Line::of("#"), &source).unwrap();
    assert_eq!(names(&found), vec!["#src/", "#tests/", "#Makefile"]);
    let picked = apply(&Line::of("#"), &found, &found.entries[0]);
    assert_eq!(picked.text, "#src/ ");
    let line = open(&Line::of("#"), &found, &found.entries[0], &none).unwrap();
    assert_eq!((line.text.as_str(), line.cursor), ("#src/", 5));
    let inside = complete(&line, &source).unwrap();
    assert_eq!(names(&inside), vec!["#src/ui/", "#src/main.rs"]);
    assert_eq!(open(&line, &inside, &inside.entries[1], &none), None);
}

#[test]
fn the_right_arrow_opens_a_file_on_its_functions() {
    let known = known(&["src/main.rs", "README.md"]);
    let mut source = sources(&[], &[], &known);
    source.symbols = &declared;
    let line = Line::of("see #src/");
    let found = complete(&line, &source).unwrap();
    let opened = open(&line, &found, &found.entries[0], &declared).unwrap();
    assert_eq!(opened.text, "see #src/main.rs:");
    let functions = complete(&opened, &source).unwrap();
    assert_eq!(
        names(&functions),
        vec!["#src/main.rs:main", "#src/main.rs:parse_args"]
    );
    let typed = Line::of("see #src/main.rs:par");
    let narrowed = complete(&typed, &source).unwrap();
    assert_eq!(names(&narrowed), vec!["#src/main.rs:parse_args"]);
    let picked = apply(&typed, &narrowed, &narrowed.entries[0]);
    assert_eq!(picked.text, "see #src/main.rs:parse_args ");
}

#[test]
fn at_sign_offers_only_the_agents() {
    let mut known = known(&["src/plan.rs", "plans/q1.md"]);
    known.agents = vec![entry("plan"), entry("explore")];
    let source = sources(&[], &[], &known);
    let found = complete(&Line::of("ask @pla"), &source).unwrap();
    assert_eq!(names(&found), vec!["@plan"]);
    assert_eq!(found.kind, Kind::Mention);
    let all = complete(&Line::of("@"), &source).unwrap();
    assert_eq!(names(&all), vec!["@plan", "@explore"]);
    assert!(complete(&Line::of("mail me@x"), &source).is_none());
}

#[test]
fn the_left_arrow_goes_back_one_level() {
    let known = known(&["src/ui/view.rs", "src/main.rs", "README.md"]);
    let mut source = sources(&[], &[], &known);
    source.symbols = &declared;
    let back = |text: &str| {
        let line = Line::of(text);
        let found = complete(&line, &source)?;
        Some(back(&line, &found)?.text)
    };
    assert_eq!(back("see #src/main.rs:"), Some("see #src/".to_string()));
    assert_eq!(back("see #src/main.rs:ma"), Some("see #src/".to_string()));
    assert_eq!(back("#src/ui/"), Some("#src/".to_string()));
    assert_eq!(back("#src/ui/vi"), Some("#src/".to_string()));
    assert_eq!(back("#src/"), Some("#".to_string()));
    assert_eq!(back("#REA"), None);
}

#[test]
fn a_slash_after_the_start_offers_the_skills() {
    let mut known = known(&[]);
    known.skills = vec![entry("review"), entry("spec")];
    let commands = [entry("clear"), entry("review")];
    let source = sources(&commands, &[], &known);
    let found = complete(&Line::of("do it then /"), &source).unwrap();
    assert_eq!(names(&found), vec!["/review", "/spec"]);
    let narrowed = complete(&Line::of("do it then /sp"), &source).unwrap();
    let picked = apply(&Line::of("do it then /sp"), &narrowed, &narrowed.entries[0]);
    assert_eq!(picked.text, "do it then /spec ");
    let first = complete(&Line::of("/"), &source).unwrap();
    assert_eq!(first.kind, Kind::Command);
    assert_eq!(names(&first), vec!["/clear", "/review"]);
}
