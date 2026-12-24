use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const INTERFACE: [&str; 4] = [
    "crates/commands/src",
    "crates/cli/src",
    "crates/web/src",
    "src/modes",
];
const CALLS: [&str; 2] = ["tr!(", "drawn!("];
const TEST_MARK: &str = "#[cfg(test)]\nmod tests";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sources(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    found
}

fn production(source: &str) -> &str {
    source.find(TEST_MARK).map_or(source, |at| &source[..at])
}

fn literal(rest: &str) -> Option<String> {
    let mut chars = rest.trim_start().strip_prefix('"')?.chars();
    let mut out = String::new();
    while let Some(each) = chars.next() {
        match each {
            '"' => return Some(out),
            '\\' => escaped(&mut chars, &mut out)?,
            other => out.push(other),
        }
    }
    None
}

fn escaped(chars: &mut std::str::Chars, out: &mut String) -> Option<()> {
    match chars.next()? {
        'n' => out.push('\n'),
        't' => out.push('\t'),
        'r' => out.push('\r'),
        '0' => out.push('\0'),
        '\n' => {
            let rest: String = chars.clone().collect();
            let skipped = rest.len() - rest.trim_start().len();
            for _ in rest[..skipped].chars() {
                chars.next();
            }
        }
        'u' => {
            let code: String = chars
                .by_ref()
                .skip(1)
                .take_while(|each| *each != '}')
                .collect();
            out.push(char::from_u32(u32::from_str_radix(&code, 16).ok()?)?);
        }
        other => out.push(other),
    }
    Some(())
}

fn called(source: &str, call: &str) -> Vec<String> {
    let starts = source.match_indices(call).map(|(at, _)| at);
    let named = |at: &usize| {
        let before = source[..*at].chars().next_back();
        !before.is_some_and(|each| each.is_alphanumeric() || each == '_')
    };
    let calls = starts.filter(named);
    calls
        .filter_map(|at| literal(&source[at + call.len()..]))
        .collect()
}

fn interface_texts() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for folder in INTERFACE {
        for file in sources(&root().join(folder)) {
            let text = fs::read_to_string(&file).unwrap_or_default();
            for call in CALLS {
                found.extend(called(production(&text), call));
            }
        }
    }
    found.extend(page_texts());
    found
}

const PAGE: &str = "crates/board/page";
const PAGE_AREA: &str = "board";

fn second(rest: &str) -> Option<String> {
    let after = rest.trim_start().strip_prefix('"')?;
    let after = &after[after.find('"')? + 1..];
    literal(after.trim_start().strip_prefix(',')?)
}

fn page_texts() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for entry in fs::read_dir(root().join(PAGE))
        .into_iter()
        .flatten()
        .flatten()
    {
        let text = fs::read_to_string(entry.path()).unwrap_or_default();
        for call in ["t(", "around("] {
            found.extend(called(&text, call));
        }
        found.extend(called(&text, "many("));
        for (at, call) in text.match_indices("many(") {
            found.extend(second(&text[at + call.len()..]));
        }
    }
    found
}

const CORE: [&str; 8] = [
    "core/crates/sdk/src",
    "core/crates/encoding/src",
    "core/crates/providers/src",
    "core/crates/toml/src",
    "core/crates/harness/src",
    "core/crates/runtime/src",
    "core/crates/telemetry/src",
    "engine/machine/src",
];
const CHANNEL: [&str; 11] = [
    "crates/words/src",
    "crates/board/src",
    "crates/saml/src",
    "crates/sso/src",
    "crates/browser/src",
    "crates/remote/src",
    "crates/local/src",
    "crates/cli/src",
    "crates/web/src",
    "crates/commands/src",
    "src",
];
const CORE_AREA: &str = "core_";

fn entries(area_wanted: fn(&str) -> bool) -> Vec<(&'static str, BTreeSet<String>)> {
    words::catalogs()
        .into_iter()
        .map(|(language, files)| {
            let keys = files
                .into_iter()
                .filter(|(area, _)| area_wanted(area))
                .flat_map(|(_, text)| words::parse(text))
                .map(|(english, _)| english)
                .collect();
            (language, keys)
        })
        .collect()
}

fn holes(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(escaped) = tail.strip_prefix("{{") {
            out.push_str("{{");
            rest = escaped;
            continue;
        }
        let end = tail.find('}').filter(|end| {
            tail[1..*end]
                .chars()
                .all(|each| each.is_alphanumeric() || "_:.<>^#?$+-".contains(each))
        });
        match end {
            Some(end) => {
                out.push_str("{}");
                rest = &tail[end + 1..];
            }
            None => {
                out.push('{');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn literals(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find(['"', '\'']) {
        let tail = &rest[at..];
        if let Some(after) = tail.strip_prefix('\'') {
            let skip = char_literal(after).unwrap_or(0);
            rest = &tail[1 + skip..];
            continue;
        }
        let raw = rest[..at].ends_with('r') || rest[..at].ends_with("r#");
        if raw {
            let end = tail[1..].find('"').map_or(tail.len(), |end| end + 2);
            rest = &tail[end.min(tail.len())..];
            continue;
        }
        match literal(tail) {
            Some(text) => {
                let width = closing(tail);
                found.push(holes(&text));
                rest = &tail[width..];
            }
            None => rest = &tail[1..],
        }
    }
    found
}

fn char_literal(after: &str) -> Option<usize> {
    let mut chars = after.char_indices();
    let (_, first) = chars.next()?;
    let (end, _) = if first == '\\' {
        chars.find(|(_, each)| *each == '\'')?
    } else {
        chars.next().filter(|(_, each)| *each == '\'')?
    };
    Some(end + 1)
}

fn closing(tail: &str) -> usize {
    let mut escaped = false;
    for (at, each) in tail.char_indices().skip(1) {
        match (escaped, each) {
            (true, _) => escaped = false,
            (false, '\\') => escaped = true,
            (false, '"') => return at + 1,
            _ => {}
        }
    }
    tail.len()
}

fn data(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(data(&path));
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            found.push(path);
        }
    }
    found
}

fn strings(value: &json::Value, found: &mut BTreeSet<String>) {
    match value {
        json::Value::String(text) => {
            found.insert(holes(text));
        }
        json::Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        json::Value::Object(fields) => fields.iter().for_each(|(_, item)| strings(item, found)),
        _ => {}
    }
}

fn core_texts() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let core = CORE.iter().map(|folder| rules::root().join(folder));
    let channel = CHANNEL.iter().map(|folder| root().join(folder));
    for folder in core.chain(channel) {
        for file in sources(&folder) {
            let text = fs::read_to_string(&file).unwrap_or_default();
            found.extend(literals(production(&text)));
        }
        for file in data(&folder) {
            let text = fs::read_to_string(&file).unwrap_or_default();
            strings(&json::parse(&text).unwrap_or(json::Value::Null), &mut found);
        }
    }
    found
}

#[test]
fn every_language_translates_every_interface_text() {
    let shown = interface_texts();
    for (language, keys) in entries(|area| !area.starts_with(CORE_AREA)) {
        let missing: Vec<&String> = shown.iter().filter(|text| !keys.contains(*text)).collect();
        assert!(
            missing.is_empty(),
            "add these to crates/words/src/{}/ as `english<TAB>translation`: {missing:#?}",
            language.to_lowercase()
        );
    }
}

#[test]
fn every_translation_belongs_to_a_text_the_interface_still_shows() {
    let shown = interface_texts();
    for (language, keys) in entries(|area| !area.starts_with(CORE_AREA)) {
        let unused: Vec<&String> = keys.iter().filter(|key| !shown.contains(*key)).collect();
        assert!(
            unused.is_empty(),
            "remove these from crates/words/src/{}/, no tr! shows them: {unused:#?}",
            language.to_lowercase()
        );
    }
}

#[test]
fn the_area_of_the_board_s_page_holds_each_of_its_texts_and_nothing_else() {
    let shown = page_texts();
    for (language, keys) in entries(|area| area == PAGE_AREA) {
        let folder = language.to_lowercase();
        let missing: Vec<&String> = shown.difference(&keys).collect();
        let unused: Vec<&String> = keys.difference(&shown).collect();
        assert!(
            missing.is_empty() && unused.is_empty(),
            "in crates/words/src/{folder}/board.tsv add {missing:#?} and remove {unused:#?}"
        );
    }
}

const NOT_A_SENTENCE: [&str; 20] = [
    "<link rel=",
    "M11.571 ",
    "HTTP 50",
    "query=query(",
    "GET ",
    "POST ",
    "PUT ",
    "PATCH ",
    "DELETE ",
    "statusCategory != ",
    "POSIX path of ",
    "--title=",
    "Basic ",
    "Bearer ",
    "{} /api/",
    "error: {}",
    "feat: ",
    "fix: address",
    "On \"{}\": {}",
    "{}\n\nThe person asked",
];
const FOR_OTHERS: [&str; 58] = [
    "chore: take in what was sent to {}",
    "agent start",
    "conversation compact",
    "conversation rewrite",
    "Something went wrong while executing your query",
    "Base branch was modified",
    "could not read Username",
    "update start",
    "{} cloud update",
    " in the background",
    "(no new output)",
    "Started ",
    "exited with status ",
    "git lfs ",
    "git-lfs ",
    "ref: refs/heads/",
    "leftover conflict marker",
    "rename from ",
    "blocked by the ",
    " guardrail: ",
    "daemon run",
    "server start",
    "issue move",
    "review map",
    "review skip",
    "diff --git ",
    "project memory",
    "project members",
    "task title",
    "task priority",
    "task type",
    "user story",
    "new feature",
    "nova funcionalidade",
    "task result",
    "pull request merged",
    "build clear",
    "Signature: 8a477f597d28d172789f06886806bc55",
    "pull request open",
    "pull request push",
    "In Review",
    "Code Review",
    "Em revisão",
    "In Progress",
    "Em andamento",
    "Pull request opened by the agent: {}",
    "Telemetry was not sent",
    "already exists",
    "accept edits",
    "!gh auth git-credential",
    "unknown flag",
    "HTTP 401",
    ": no answer",
    "data: {}\n\n",
    ": open\n\n",
    ": beat\n\n",
    "- {}",
    "- {}\n",
];

const NOT_FOR_THE_PERSON: [&str; 6] = [
    "supervising",
    "acts",
    "catalog",
    "offering",
    "prompts",
    "tests",
];

fn board_sentences() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for file in sources(&root().join("crates/board/src")) {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if ["frames.rs", "noting.rs", "testing.rs", "tests.rs"].contains(&name.as_ref())
            || file.iter().any(|part| {
                let part = part.to_string_lossy();
                NOT_FOR_THE_PERSON.contains(&part.trim_end_matches(".rs"))
            })
        {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap_or_default();
        found.extend(literals(production(&text)));
    }
    let word = |text: &&String| {
        let letters = text.replace("{}", "");
        let mut words = letters.split_whitespace();
        words.any(|word| word.chars().filter(|each| each.is_alphabetic()).count() > 1)
    };
    let said = |text: &String| text.contains(' ') && word(&text);
    let apart = |text: &String| {
        NOT_A_SENTENCE.iter().any(|start| text.starts_with(start))
            || FOR_OTHERS.contains(&text.as_str())
    };
    found.retain(|text| said(text) && !apart(text));
    found
}

#[test]
fn every_sentence_the_board_says_to_the_person_is_translated() {
    let said = board_sentences();
    for (language, keys) in entries(|_| true) {
        let missing: Vec<&String> = said.iter().filter(|text| !keys.contains(*text)).collect();
        assert!(
            missing.is_empty(),
            "add these to crates/words/src/{}/core_board.tsv: {missing:#?}",
            language.to_lowercase()
        );
    }
}

#[test]
fn every_core_translation_matches_a_text_the_core_still_writes() {
    let written = core_texts();
    for (language, keys) in entries(|area| area.starts_with(CORE_AREA)) {
        let gone: Vec<&String> = keys.iter().filter(|key| !written.contains(*key)).collect();
        assert!(
            gone.is_empty(),
            "the core no longer writes these; fix or remove them in crates/words/src/{}/core_*.tsv: {gone:#?}",
            language.to_lowercase()
        );
    }
}

#[test]
fn every_language_translates_the_same_core_texts() {
    let all = entries(|area| area.starts_with(CORE_AREA));
    let union: BTreeSet<&String> = all.iter().flat_map(|(_, keys)| keys).collect();
    for (language, keys) in &all {
        let missing: Vec<&&String> = union.iter().filter(|key| !keys.contains(**key)).collect();
        assert!(
            missing.is_empty(),
            "add these to crates/words/src/{}/core_*.tsv: {missing:#?}",
            language.to_lowercase()
        );
    }
}

#[test]
fn core_texts_are_read_as_templates_whatever_their_holes_are_called() {
    let source = "let a = format!(\"retrying in {secs}s ({:>3} of {total})\"); let c = '\"'; let d = \"{{x}}\";";
    assert_eq!(
        literals(source),
        vec![
            "retrying in {}s ({} of {})".to_string(),
            "{{x}}".to_string()
        ]
    );
}

#[test]
fn only_the_translating_calls_count_and_not_a_macro_that_ends_like_one() {
    let source = "let a = tr!(\"Shown\"); let b = include_str!(\"data.json\");";
    assert_eq!(called(source, "tr!("), vec!["Shown".to_string()]);
}

#[test]
fn texts_are_read_from_the_call_as_the_compiler_reads_them() {
    assert_eq!(
        literal(" \"a \\\"b\\\"\\n\" , x").as_deref(),
        Some("a \"b\"\n")
    );
    assert_eq!(
        literal("\"one \\\n        two\")").as_deref(),
        Some("one two")
    );
    assert_eq!(literal("\"\\u{2192}\")").as_deref(), Some("\u{2192}"));
    assert_eq!(literal("name)"), None);
}

const SPOKEN_HERE: [&str; 35] = [
    "src/hooks/guardrails",
    "src/hooks/isolated.rs",
    "src/hooks/limit.rs",
    "src/veil/outbound.rs",
    "src/mail/send.rs",
    "src/mail/mod.rs",
    "src/tools/advisor.rs",
    "src/tools/args.rs",
    "src/tools/ask_user.rs",
    "src/tools/background.rs",
    "src/tools/bash",
    "src/tools/code/mod.rs",
    "src/tools/code/output.rs",
    "src/tools/code/runner.rs",
    "src/tools/code/script.rs",
    "src/tools/connector/lookup.rs",
    "src/tools/cron/mod.rs",
    "src/tools/edit_file.rs",
    "src/tools/find.rs",
    "src/tools/glob.rs",
    "src/tools/grep",
    "src/tools/monitor.rs",
    "src/tools/notebook.rs",
    "src/tools/present_plan.rs",
    "src/tools/read_file.rs",
    "src/tools/run_command.rs",
    "src/tools/todo_write.rs",
    "src/tools/walk.rs",
    "src/tools/web_fetch.rs",
    "src/tools/web_search.rs",
    "src/tools/write_file.rs",
    "crates/local/src/files",
    "crates/local/src/files.rs",
    "crates/local/src/sandbox",
    "crates/local/src/shell.rs",
];
const SPOKEN_CORE: [&str; 12] = [
    "core/crates/runtime/src/batch.rs",
    "core/crates/runtime/src/call.rs",
    "core/crates/runtime/src/fold.rs",
    "core/crates/runtime/src/grouped.rs",
    "core/crates/runtime/src/nested.rs",
    "core/crates/harness/src/dispatch.rs",
    "core/crates/harness/src/gate.rs",
    "core/crates/harness/src/notes.rs",
    "core/crates/harness/src/engine",
    "core/crates/sdk/src/cut.rs",
    "core/crates/sdk/src/tool.rs",
    "engine/machine/src/curl.rs",
];
const FOR_THE_MODEL: [&str; 3] = ["fn description(", "fn schema(", "fn about("];
const NOT_SAID: [&str; 23] = [
    "echo $$ > ",
    "no program runs commands on a worker",
    "\n  done\n",
    " != config ]",
    " | while IFS=",
    " || return\n",
    "'safe.bareRepository",
    "/*\n!/.gitignore",
    "<page url=",
    "Execute JavaScript",
    "Hands a task",
    "Run it apart",
    "Search the web",
    "Web search is not available",
    "[ \"$__status",
    "git ",
    "if (set -o pipefail)",
    "include\n",
    "node -",
    "silent\n",
    "worktree gives the agent",
    "{{{{.Driver",
    "{}{}\n__status",
];

fn said_aloud(source: &str) -> BTreeSet<String> {
    let mut kept = production(source).to_string();
    for start in FOR_THE_MODEL {
        while let Some(at) = kept.find(start) {
            let end = kept[at..]
                .find("\n    }\n")
                .map_or(kept.len(), |end| at + end + 7);
            kept.replace_range(at..end, "");
        }
    }
    let sentence = |text: &String| {
        let bare = text.replace("{}", " ");
        let words = bare.split_whitespace();
        let words = words.filter(|word| word.chars().filter(|c| c.is_alphabetic()).count() > 1);
        words.count() > 2 && !NOT_SAID.iter().any(|start| text.starts_with(start))
    };
    literals(&kept).into_iter().filter(sentence).collect()
}

#[test]
fn everything_the_program_says_of_a_call_is_translated() {
    let mut said = BTreeSet::new();
    let here = SPOKEN_HERE.map(|path| root().join(path));
    let core = SPOKEN_CORE.map(|path| rules::root().join(path));
    for place in here.into_iter().chain(core) {
        let found = match place.is_dir() {
            true => sources(&place),
            false => vec![place.clone()],
        };
        assert!(!found.is_empty(), "{}", place.display());
        let found = found.into_iter().filter(|file| {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            !["tests.rs", "testing.rs"].contains(&name.as_ref())
        });
        for file in found {
            let text = fs::read_to_string(&file).unwrap();
            said.extend(said_aloud(&text));
        }
    }
    assert!(said.len() > 200, "{}", said.len());
    for (language, keys) in entries(|area| area != PAGE_AREA) {
        let missing: Vec<&String> = said.difference(&keys).collect();
        assert!(
            missing.is_empty(),
            "add these to crates/words/src/{}/core_domain.tsv, or to NOT_SAID when no person reads them: {missing:#?}",
            language.to_lowercase()
        );
    }
}

const REFUSALS: [(&str, &[&str]); 2] = [
    ("src/hooks/guardrails", &["Err(format!(", "Err("]),
    ("src/modes", &["Deny(format!(", "Deny("]),
];

#[test]
fn every_reason_a_guardrail_or_a_mode_refuses_a_call_with_is_translated() {
    let mut said = BTreeSet::new();
    for (folder, calls) in REFUSALS {
        let files = sources(&root().join(folder)).into_iter();
        for file in
            files.filter(|file| !file.ends_with("testing.rs") && !file.ends_with("tests.rs"))
        {
            let text = fs::read_to_string(&file).unwrap_or_default();
            for call in calls {
                said.extend(called(production(&text), call).iter().map(|one| holes(one)));
            }
        }
    }
    assert!(said.len() > 15, "{said:#?}");
    for (language, keys) in entries(|area| area.starts_with(CORE_AREA)) {
        let missing: Vec<&String> = said.difference(&keys).collect();
        assert!(
            missing.is_empty(),
            "add these to crates/words/src/{}/core_domain.tsv: {missing:#?}",
            language.to_lowercase()
        );
    }
}

const PAGE_WORDS: usize = 8;
const LABEL_WORDS: usize = 6;
const CONSEQUENCES: [&str; 4] = [
    "Delete “{}”? Its folders stay on disk.",
    "Delete “{}”? Unpushed work is lost.",
    "Stop the agent and delete “{}”? Unpushed work is lost.",
    "Later edits to these files are lost. Other files stay.",
];
const REMEDIES: [&str; 1] = ["Set the address people open first: {} server url https://…"];
const CATALOG: &str = "native/development-workflow/catalog.json";
const LABELS: [&str; 4] = ["label", "title", "signin_label", "token_label"];

fn explains(text: &str, most: usize) -> bool {
    text.split_whitespace().count() > most || text.contains(". ")
}

fn labels(value: &json::Value, found: &mut Vec<String>) {
    match value {
        json::Value::Array(items) => items.iter().for_each(|item| labels(item, found)),
        json::Value::Object(fields) => {
            for (key, item) in fields {
                let label = item.as_str().filter(|_| LABELS.contains(&key.as_str()));
                found.extend(label.map(str::to_string));
                labels(item, found);
            }
        }
        _ => {}
    }
}

#[test]
fn the_board_s_page_carries_no_explanatory_text() {
    let mut prose = page_texts();
    prose.retain(|text| {
        let kept = CONSEQUENCES.contains(&text.as_str()) || REMEDIES.contains(&text.as_str());
        explains(text, PAGE_WORDS) && !kept
    });
    assert!(
        prose.is_empty(),
        "say it in the title or the button, in {PAGE_WORDS} words at most: {prose:#?}"
    );
}

#[test]
fn a_slash_command_says_what_it_does_in_a_few_words() {
    let mut seen = 0;
    for file in sources(&root().join("crates/commands/src/slash")) {
        let text = fs::read_to_string(&file).unwrap_or_default();
        let source = production(&text);
        for (at, mark) in source.match_indices("fn description(&self) -> &'static str {") {
            let said = called(&source[at + mark.len()..], "tr!(");
            let said = said.first().map(String::as_str).unwrap_or_default();
            let long = explains(said, LABEL_WORDS) || said.contains(['/', ':']);
            assert!(!said.is_empty() && !long, "{}: {said}", file.display());
            seen += 1;
        }
    }
    assert!(seen > 0, "no command was read");
}

#[test]
fn the_setup_of_a_tool_names_its_fields_without_explaining_them() {
    let text = fs::read_to_string(root().join(CATALOG)).unwrap_or_default();
    let mut found = Vec::new();
    labels(&json::parse(&text).unwrap_or(json::Value::Null), &mut found);
    assert!(!found.is_empty(), "no label was read from {CATALOG}");
    found.retain(|label| explains(label, LABEL_WORDS));
    assert!(
        found.is_empty(),
        "name the field, and explain it in the README: {found:#?}"
    );
}

#[test]
fn every_note_the_board_tells_apart_is_one_the_sources_still_write() {
    let noting = root().join("crates/board/src/showing/noting.rs");
    let known = fs::read_to_string(&noting).unwrap();
    let known = known.split("const LOOKS").nth(1).unwrap();
    let known = literals(production(known));
    let mut written = BTreeSet::new();
    let core = CORE.iter().map(|folder| rules::root().join(folder));
    for folder in core
        .chain(CHANNEL.iter().map(|folder| root().join(folder)))
        .chain([root().join("native/development-workflow/src")])
    {
        for file in sources(&folder).into_iter().filter(|file| *file != noting) {
            let text = fs::read_to_string(&file).unwrap_or_default();
            written.extend(literals(production(&text)));
        }
    }
    let known: Vec<&String> = known.iter().filter(|text| text.contains(' ')).collect();
    assert!(known.len() > 15, "{known:#?}");
    for template in known {
        let found = written.iter().any(|text| {
            let filled = text.replace("{}", "x");
            words::fits(template, &filled).is_some() || {
                let start = template.split("{}").next().unwrap_or("");
                start.len() > 12 && text.starts_with(start)
            }
        });
        assert!(found, "no source writes this note any more: {template}");
    }
}

#[test]
fn every_refusal_and_question_of_a_guardrail_has_a_short_form_in_every_language() {
    const REASON: usize = 40;
    const PART: &str = "a ";
    let known: BTreeSet<String> = entries(|area| area == "core_domain")
        .into_iter()
        .flat_map(|(_, keys)| keys)
        .collect();
    let mut said = BTreeSet::new();
    for file in sources(&root().join("src/hooks/guardrails")) {
        let text = fs::read_to_string(&file).unwrap_or_default();
        said.extend(literals(production(&text)));
    }
    said.retain(|text| text.len() > REASON && known.contains(text) && !text.starts_with(PART));
    assert!(said.len() > 20, "{said:#?}");
    for reason in said {
        let filled = reason.replace("{}", "x");
        for lead in ["blocked by the git guardrail", "the git guardrail asks"] {
            let whole = format!("{lead}: {filled}");
            let english = words::brief("en", &whole, "App");
            let english = english.unwrap_or_else(|| {
                panic!("add a short form to crates/words/src/briefs.rs for: {reason}")
            });
            for language in ["en", "pt", "es", "fr", "de", "it"] {
                let short = words::brief(language, &whole, "App").unwrap_or_default();
                assert!(short.chars().count() <= 80, "{language}: {short}");
                assert!(!short.contains([';', '\n', '`']), "{language}: {short}");
                assert!(!short.contains(". "), "{language}: {short}");
                assert!(language == "en" || short != english, "{language}: {short}");
            }
        }
    }
}
