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
    let told = format!("bloqueado pela proteção edits: {told}");
    assert_eq!(text(&blocked, "told"), told);
    for (status, output) in [
        ("done", output.as_str()),
        ("failed", "exit status 1:\\nYes"),
        ("failed", "permission denied"),
    ] {
        assert_eq!(shown(status, output).get("told"), None, "{output}");
    }
}

#[test]
fn a_refusal_is_told_whole_in_one_language_or_left_as_it_was_written() {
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
        "bloqueado pela proteção sandbox: /etc/x fica fora do sandbox em que esta sessão roda, que contém só a área de trabalho /w e um /tmp próprio"
    );
    for language in ["pt", "es", "fr", "de", "it"] {
        let told = shown(language, known).unwrap();
        assert!(!told.contains("outside") && !told.contains("blocked by"));
        for unknown in [
            "blocked by the team guardrail: ask Ana before this",
            "blocked by the team guardrail: no",
        ] {
            assert_eq!(shown(language, unknown), None, "{unknown}");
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
    let form = r#"{"kind":"dialog","dialog":{"kind":"form","title":"Back","steps":[{"header":"Name","choices":["Yes","other"]}]}}"#;
    let form = item(form);
    let form = form.get("dialog").unwrap();
    assert_eq!(text(form, "title"), "Voltar");
    let step = &list(form, "steps")[0];
    assert_eq!(text(step, "header"), "Nome");
    assert_eq!(step.get("choices"), Some(&parsed(r#"["Yes","other"]"#)));
    assert_eq!(step.get("shown"), Some(&parsed(r#"["Sim","other"]"#)));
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
    assert_eq!(same, parsed(&given));
}
