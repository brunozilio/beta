use super::ORIGIN;
use super::decode::{Fold, close_text, close_thinking, or_else};
use crate::ai_providers::jv::Jv;
use crate::ai_providers::wires::common::put;
use json::Value;
use sdk::{Block, Event};

fn asked(fold: &mut Fold, queries: &Value) {
    for query in queries.as_list() {
        let text = query.as_text();
        if !text.trim().is_empty() && !fold.queries.iter().any(|known| known == text) {
            fold.queries.push(text.to_string());
        }
    }
}

fn search_id(fold: &Fold, at: usize) -> String {
    format!("search_{}_{at}", or_else(&fold.response, ORIGIN))
}

pub(super) fn server_tool(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) {
    close_text(fold, out);
    close_thinking(fold, out);
    put(
        out,
        Block::Native {
            origin: ORIGIN.to_string(),
            item: given.clone(),
        },
    );
    let called = given.at("toolCall");
    if called.text("toolType") != "GOOGLE_SEARCH_WEB" {
        return;
    }
    let queries = called.at("args").at("queries");
    asked(fold, queries);
    let id = match called.text("id") {
        "" => search_id(fold, fold.open.len() + 1),
        known => known.to_string(),
    };
    fold.open.push(id.clone());
    let query: Vec<&str> = queries.as_list().iter().map(Value::as_text).collect();
    out.push(Event::Searching {
        id,
        query: query.join("; "),
    });
}

pub(super) fn grounding(fold: &mut Fold, metadata: &Value) {
    asked(fold, metadata.at("webSearchQueries"));
    for chunk in metadata.list("groundingChunks") {
        let web = chunk.at("web");
        if web.text("uri").is_empty() {
            continue;
        }
        let source = format!("{}\n{}", web.text("title"), web.text("uri"));
        if !fold.sources.contains(&source) {
            fold.sources.push(source);
        }
    }
}

pub(super) fn searched(fold: &mut Fold, out: &mut Vec<Event>) {
    if !fold.queries.is_empty() && fold.open.is_empty() {
        let id = search_id(fold, 1);
        fold.open = vec![id.clone()];
        out.push(Event::Searching {
            id,
            query: fold.queries.join("; "),
        });
    }
    for id in &fold.open {
        out.push(Event::Searched {
            id: id.clone(),
            found: fold.sources.join("\n\n"),
        });
    }
}
