use super::{Reading, plain};

#[test]
fn a_whole_sentence_is_ready_before_the_line_ends() {
    let mut reading = Reading::default();
    reading.add("Claro, posso ajudar. Agora vamos");
    assert_eq!(
        reading.ready(false).as_deref(),
        Some("Claro, posso ajudar.")
    );
    assert_eq!(reading.ready(false), None);
    reading.add(" ver isso.\n");
    assert_eq!(
        reading.ready(false).as_deref(),
        Some("Agora vamos ver isso.")
    );
}

#[test]
fn code_is_never_read_aloud() {
    let mut reading = Reading::default();
    reading.add("Veja:\n```rust\nfn main() {}\n```\nPronto.\n");
    assert_eq!(reading.ready(false).as_deref(), Some("Veja:\nPronto."));
}

#[test]
fn what_is_left_comes_out_at_the_end() {
    let mut reading = Reading::default();
    reading.add("Sem ponto no fim");
    assert_eq!(reading.ready(false), None);
    assert!(reading.waiting());
    assert_eq!(reading.ready(true).as_deref(), Some("Sem ponto no fim"));
    assert!(!reading.waiting());
}

#[test]
fn marks_of_formatting_are_left_out() {
    assert_eq!(plain("## **Resumo** do `teste`"), "Resumo do teste");
    assert_eq!(
        plain("- veja [o guia](https://exemplo.com) agora"),
        "veja o guia agora"
    );
    assert_eq!(
        plain("2. depois rode https://x.y/z isto"),
        "depois rode isto"
    );
    assert_eq!(plain("| a | b |"), "a , b");
}
