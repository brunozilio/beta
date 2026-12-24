use super::Showing;
use crate::testing::parsed;
use crate::value::{list, object, string, text};
use json::Value;

fn in_portuguese(given: &str) -> Value {
    Showing::asked("language=pt").shown(parsed(given))
}

fn item(given: &str) -> Value {
    let card = in_portuguese(&format!(r#"{{"items":[{given}]}}"#));
    list(&card, "items")[0].clone()
}

#[test]
fn the_page_gets_its_texts_in_the_language_it_asks_for() {
    let told = Showing::asked("x=1&language=fr-CA").words();
    assert_eq!(text(&told, "language"), "fr");
    assert_eq!(
        text(told.get("words").unwrap(), "New task"),
        "Nouvelle tâche"
    );
    let told = Showing::asked("language=ja").words();
    assert_eq!(text(&told, "language"), "en");
    assert_eq!(told.get("words"), Some(&Value::Object(Vec::new())));
}

#[test]
fn a_stored_note_and_an_error_are_translated_when_shown_and_a_name_in_them_is_not() {
    let note = item(r#"{"kind":"note","text":"Branch fix from main in Board"}"#);
    assert_eq!(text(&note, "text"), "Branch fix a partir de main em Board");
    let error = item(r#"{"kind":"error","text":"the agent ended with status 3"}"#);
    assert_eq!(text(&error, "text"), "o agente terminou com o status 3");
    let failed = in_portuguese(r#"{"error":"the Jira space must be a key like SHOP"}"#);
    let why = "o espaço do Jira precisa ser uma chave como SHOP";
    assert_eq!(text(&failed, "error"), why);
}

#[test]
fn what_a_person_a_model_or_a_tool_wrote_is_never_translated() {
    let given = r##"{"title":"New task","description":"Yes","plan":"# Plan","items":[{"kind":"user","text":"New task"},{"kind":"text","text":"Yes"},{"kind":"result","text":"No matches"},{"kind":"tool","name":"Read","output":"Yes"},{"kind":"verdict","said":"New task"},{"kind":"ask","ask":"question","questions":[{"text":"New task","options":["Yes","No"]}],"answer":"Yes: No"}]}"##;
    assert_eq!(in_portuguese(given), parsed(given));
}

#[test]
fn why_the_program_refused_a_call_is_told_in_the_person_s_language_beside_its_own_words() {
    let path = "/srv/app/notes.md";
    let output = format!(
        "old text not found in {path}; read the file again and copy the text exactly, including whitespace"
    );
    let shown = |status: &str, output: &str| {
        item(&format!(
            r#"{{"kind":"tool","name":"Edit","status":"{status}","output":"{output}"}}"#
        ))
    };
    let failed = shown("failed", &output);
    assert_eq!(text(&failed, "output"), output);
    let told = "texto antigo não encontrado em /srv/app/notes.md; leia o arquivo de novo e copie o texto exatamente, com os espaços";
    assert_eq!(text(&failed, "told"), told);
    let blocked = shown(
        "failed",
        &format!("blocked by the edits guardrail: {output}"),
    );
    let told = format!("Não foi feito (edits): {told}");
    assert_eq!(text(&blocked, "told"), told);
    assert_eq!(shown("done", "src/a.rs").get("told"), None);
}

#[test]
fn a_refusal_is_told_short_in_one_language_or_left_as_it_was_written() {
    let shown = |language: &'static str, output: &str| {
        let given = vec![
            ("kind", string("tool")),
            ("status", string("failed")),
            ("output", string(output)),
        ];
        let given = object(vec![("items", Value::Array(vec![object(given)]))]);
        let told = Showing(language).shown(given);
        let item = &list(&told, "items")[0];
        item.get("told").map(|_| text(item, "told").to_string())
    };
    let known = "blocked by the sandbox guardrail: /etc/x is outside the sandbox this session runs in, which holds only the workspace /w and a /tmp of its own";
    assert_eq!(
        shown("pt", known).unwrap(),
        "Bloqueado: /etc/x fica fora do sandbox"
    );
    for language in ["pt", "es", "fr", "de", "it"] {
        let told = shown(language, known).unwrap();
        assert!(!told.contains("outside") && !told.contains("blocked by"));
        for unknown in [
            "blocked by the team guardrail: ask Ana before this",
            "blocked by the team guardrail: no",
        ] {
            assert_eq!(
                shown(language, unknown),
                Some(unsaid(language)),
                "{unknown}"
            );
        }
    }
}

#[test]
fn a_choice_the_board_wrote_for_the_person_is_translated() {
    let answer = |given: &str| text(&item(given), "answer").to_string();
    let always = r#"{"kind":"ask","ask":"permission","answer":"Always allow git status"}"#;
    assert_eq!(answer(always), "Sempre permitir git status");
    let left = r#"{"kind":"ask","ask":"question","answer":"Name: no answer\nColor: Blue"}"#;
    assert_eq!(answer(left), "Name: sem resposta\nColor: Blue");
    let closed = r#"{"kind":"ask","ask":"question","answer":"Dismissed without an answer"}"#;
    assert_eq!(answer(closed), "Dispensada sem resposta");
    let verdict = item(r#"{"kind":"verdict","said":"Stayed in plan mode"}"#);
    assert_eq!(text(&verdict, "said"), "Continuou no modo de planejamento");
}

#[test]
fn a_printed_table_keeps_its_columns_and_a_form_the_values_it_sends_back() {
    let table = item(r#"{"kind":"console","text":"Back    one\nname    Back"}"#);
    assert_eq!(text(&table, "text"), "Voltar  one\nname    Voltar");
    let form = r#"{"kind":"dialog","dialog":{"kind":"form","title":"Back","steps":[{"header":"Name","choices":["Cancel","other"]}]}}"#;
    let form = item(form);
    let form = form.get("dialog").unwrap();
    assert_eq!(text(form, "title"), "Voltar");
    let step = &list(form, "steps")[0];
    assert_eq!(text(step, "header"), "Nome");
    assert_eq!(step.get("choices"), Some(&parsed(r#"["Cancel","other"]"#)));
    assert_eq!(step.get("shown"), Some(&parsed(r#"["Cancelar","other"]"#)));
}

#[test]
fn the_tally_under_an_answer_counts_in_the_person_s_language() {
    let tally = item(r#"{"kind":"console","text":"  5s · 3.2k in · 130 out · 0% cached"}"#);
    let said = "  5s · 3.2k de entrada · 130 de saída · 0% do cache";
    assert_eq!(text(&tally, "text"), said);
}

#[test]
fn a_sheet_of_the_console_is_read_by_its_labels_marks_and_values() {
    let sheet = r#"{"kind":"dialog","dialog":{"kind":"tabs","tabs":[{"title":"Status","lines":["Context usage","⛶ ⛶   ⛁ System prompt: 644 (0.5%)","  effort     high","Unknown command /x. Type / to see the commands."]}]}}"#;
    let sheet = item(sheet);
    let tab = &list(sheet.get("dialog").unwrap(), "tabs")[0];
    let lines = r#"["Uso do contexto","⛶ ⛶   ⛁ Prompt de sistema: 644 (0.5%)","  esforço    high","Comando desconhecido /x. Digite / para ver os comandos."]"#;
    assert_eq!(tab.get("lines"), Some(&parsed(lines)));
}

#[test]
fn a_list_of_the_program_s_own_is_translated_whole_and_one_a_person_named_is_not() {
    let first = |title: &str| {
        let given = format!(
            r#"{{"kind":"dialog","dialog":{{"title":"{title}","choices":["Connect Figma"]}}}}"#
        );
        let shown = item(&given);
        list(shown.get("dialog").unwrap(), "choices")[0].clone()
    };
    assert_eq!(first("Connectors"), Value::String("Conectar Figma".into()));
    assert_eq!(first("Sessions"), Value::String("Connect Figma".into()));
}

#[test]
fn every_place_a_card_comes_in_is_translated_and_english_changes_nothing() {
    let card = r#"{"items":[{"kind":"note","text":"Started a new conversation"}]}"#;
    let given =
        format!(r#"{{"cards":[{card}],"console":{card},"problems":["Jira: no such task"]}}"#);
    let shown = in_portuguese(&given).to_json();
    assert_eq!(shown.matches("Começou uma conversa nova").count(), 2);
    assert!(shown.contains("Jira: essa tarefa não existe"), "{shown}");
    let same = Showing::asked("language=en").shown(parsed(&given));
    let marked = given.replace("conversation\"", "conversation\",\"about\":\"new\"");
    assert_eq!(same, parsed(&marked));
}

fn unsaid(language: &str) -> String {
    let english = "This step did not work. The agent was told why and goes on from there.";
    let said = words::tr_in(language, english).to_string();
    assert_ne!(said, english, "{language}");
    said
}

fn outcome(language: &str, (name, status, output): (&str, &str, &str)) -> Option<String> {
    super::told::outcome(language, (name, output), status == "failed")
}

const LANGUAGES: [&str; 5] = ["pt", "es", "fr", "de", "it"];

#[test]
fn what_a_guardrail_asks_reaches_the_person_short_in_their_language() {
    let asked = |language: &'static str, reason: &str| {
        let given = vec![
            ("kind", string("ask")),
            ("ask", string("permission")),
            ("reason", string(reason)),
        ];
        let given = object(vec![("items", Value::Array(vec![object(given)]))]);
        let told = Showing(language).shown(given);
        text(&list(&told, "items")[0], "reason").to_string()
    };
    let git = "the git guardrail asks: this writes in $d/.git, inside a git folder, where a change can make later git commands run a program. Accept only if you asked for this";
    assert_eq!(
        asked("pt", git),
        "Escreve em $d/.git, dentro de uma pasta do git"
    );
    for language in LANGUAGES {
        for reason in [
            git,
            "the team guardrail asks: ask Ana",
            "check with Ana first",
        ] {
            let said = asked(language, reason);
            for english in ["guardrail", "asks", "Accept only", "Ana", " the "] {
                assert!(!said.contains(english), "{language}: {said}");
            }
        }
    }
    assert_eq!(
        asked("en", git),
        "It writes in $d/.git, inside a git folder"
    );
}

#[test]
fn what_the_program_says_of_a_call_is_told_and_what_a_command_printed_is_not() {
    let pt = |given| outcome("pt", given);
    let started = "Started bg_1 in the background. Read its output with TaskOutput and stop it with TaskStop.";
    assert_eq!(
        pt(("Bash", "done", started)).unwrap(),
        "bg_1 começou em segundo plano."
    );
    let replaced = "Replaced 2 occurrence(s) in src/a.rs";
    assert_eq!(
        pt(("Edit", "done", replaced)).unwrap(),
        "2 trecho(s) trocado(s) em src/a.rs"
    );
    let timed = "the command timed out after 50 ms and was killed; raise the timeout or run something shorter; it printed this before:\nFinished in 2s";
    let said = pt(("Bash", "failed", timed)).unwrap();
    assert!(
        said.ends_with("Antes disso mostrou:\nFinished in 2s"),
        "{said}"
    );
    assert!(!said.contains("timed out"), "{said}");
    let failed = "exit status 1:\nerror: could not compile `api`\n... 9 lines (99 characters) left out here\n... 3 of them look like errors:\nerror[E0425]";
    assert_eq!(
        pt(("Bash", "failed", failed)).unwrap(),
        "Terminou com status 1:\nerror: could not compile `api`\n... 9 linhas (99 caracteres) omitidas aqui\n... 3 delas parecem erros:\nerror[E0425]"
    );
    for printed in [
        "Finished in 2s",
        "the build failed: no space",
        "Wrote 3 lines (4 bytes) to a",
    ] {
        assert_eq!(pt(("Bash", "done", printed)), None, "{printed}");
        assert_eq!(pt(("Read", "done", printed)), None, "{printed}");
    }
}

#[test]
fn a_failure_no_one_translated_never_shows_in_english_but_for_another_service_s_words() {
    for language in LANGUAGES {
        for name in ["Edit", "Read", "NewTool", "Bash"] {
            let said = outcome(language, (name, "failed", "something nobody foresaw"));
            assert_eq!(said, Some(unsaid(language)), "{name}");
        }
        let theirs = outcome(
            language,
            ("ConnectorGet", "failed", "issue ABC-1 is closed"),
        );
        assert_eq!(theirs, None);
    }
}

#[test]
fn a_cut_output_shows_one_line_where_the_cut_is_and_never_the_note_kept_for_the_agent() {
    let printed = "a\n... 9 lines (99 characters) left out here\n... 1 of them look like errors:\nerror: b\n... the last lines:\nc\n... only the first and last lines were kept; the agent read the rest";
    let left = |language: &str| {
        words::tr_in(
            words::known(language).unwrap(),
            "... {} lines ({} characters) left out here",
        )
        .replacen("{}", "9", 1)
        .replacen("{}", "99", 1)
    };
    for language in LANGUAGES.into_iter().chain(["en"]) {
        for name in ["Bash", "Read"] {
            let item = object(vec![
                ("kind", string("tool")),
                ("name", string(name)),
                ("status", string("done")),
                ("output", string(printed)),
            ]);
            let shown = Showing(words::known(language).unwrap())
                .shown(object(vec![("items", Value::Array(vec![item]))]));
            let item = &list(&shown, "items")[0];
            assert_eq!(
                text(item, "output"),
                "a\n... 9 lines (99 characters) left out here\nerror: b\nc"
            );
            let told = item
                .get("told")
                .and_then(Value::as_str)
                .unwrap_or(text(item, "output"));
            assert_eq!(
                told,
                format!("a\n{}\nerror: b\nc", left(language)),
                "{language} {name}"
            );
        }
    }
}

#[test]
fn a_guardrail_is_told_with_short_paths_and_its_whole_words_stay_only_to_be_copied() {
    let store = "blocked by the store guardrail: /home/ana/.app/x is inside /home/ana/.app, where the program keeps its own settings";
    let git = "the git guardrail asks: this writes in /home/ana/w/pay/.git, inside a git folder, where a change can run a program";
    let given = format!(
        r#"{{"worktree":"/home/ana/w","items":[{{"kind":"tool","name":"Bash","status":"failed","output":"{store}"}},{{"kind":"ask","ask":"permission","reason":"{git}"}},{{"kind":"tool","name":"Bash","status":"done","output":"{store}"}}]}}"#
    );
    for (language, blocked, asked) in [
        (
            "pt",
            "Bloqueado: ~/.app guarda logins e configurações do ",
            "Escreve em pay/.git, dentro de uma pasta do git",
        ),
        (
            "en",
            "Blocked: ~/.app holds ",
            "It writes in pay/.git, inside a git folder",
        ),
    ] {
        let shown = Showing(language).shown(parsed(&given));
        let items = list(&shown, "items");
        assert!(text(&items[0], "told").starts_with(blocked), "{language}");
        assert_eq!(text(&items[0], "output"), store);
        assert_eq!(text(&items[1], "reason"), asked);
        assert_eq!(text(&items[1], "whole"), git);
        assert_eq!(items[2].get("told"), None);
    }
}
