use super::*;
use crate::value::is_true;
use crate::value::texts;

fn page() -> Value {
    json::parse(r#"{ "candidates": [
            { "ref": "ref_1", "role": "link", "name": "Home", "visible": true, "interactive": true, "attrs": { "href": "/" } },
            { "ref": "ref_2", "role": "textbox", "name": "Search products", "visible": true, "interactive": true, "attrs": { "placeholder": "Search products", "type": "search" }, "context": "header" },
            { "ref": "ref_3", "role": "button", "name": "Search", "visible": true, "interactive": true },
            { "ref": "ref_4", "role": "heading", "name": "Organic mango, 1 kg", "visible": true },
            { "ref": "ref_5", "role": "button", "name": "Add to cart", "visible": true, "interactive": true, "context": "Organic mango, 1 kg" },
            { "ref": "ref_6", "role": "button", "name": "Sign in", "visible": true, "interactive": true },
            { "ref": "ref_7", "role": "textbox", "name": "Email", "visible": false, "interactive": true, "attrs": { "type": "email" } },
            { "ref": "ref_8", "role": "button", "name": "Upload", "interactive": true, "attrs": { "type": "file" } }
        ]}"#)
        .unwrap()
}

fn first(query: &str) -> String {
    let page = page();
    let ranked = rank(query, list(&page, "candidates"));
    ranked
        .first()
        .map(|scored| text(scored.candidate, "ref").to_string())
        .unwrap_or_default()
}

#[test]
fn purpose_and_text_queries_put_the_right_element_first() {
    assert_eq!(first("search bar"), "ref_2");
    assert_eq!(first("search button"), "ref_3");
    assert_eq!(first("add to cart button"), "ref_5");
    assert_eq!(first("organic mango product"), "ref_4");
    assert_eq!(first("sign in button"), "ref_6");
    assert_eq!(first("email field"), "ref_7");
    assert_eq!(first("file upload"), "ref_8");
}

#[test]
fn nothing_matching_says_so_and_matches_list_refs_roles_and_names() {
    assert!(texts(&answer("checkout wizard", &page(), None)).starts_with("No elements found"));
    let found = texts(&answer("search", &page(), None));
    assert!(found.starts_with("Found "), "{found}");
    assert!(found.contains("- ref_3: button \"Search\""), "{found}");
    assert!(found.contains("placeholder=\"Search products\""), "{found}");
    assert!(is_true(&answer(" ", &page(), None), "isError"));
}

#[test]
fn more_than_twenty_matches_are_cut_with_a_note() {
    let many: Vec<String> = (0..30)
        .map(|n| {
            format!(r#"{{"ref":"ref_{n}","role":"link","name":"Product {n}","interactive":true}}"#)
        })
        .collect();
    let page = json::parse(&format!(r#"{{"candidates":[{}]}}"#, many.join(","))).unwrap();
    let found = texts(&answer("product link", &page, None));
    assert!(found.starts_with("Found 20 matching elements"), "{found}");
    assert!(
        found.contains("More than 20 elements match (30 in all)"),
        "{found}"
    );
}
