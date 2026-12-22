use super::{branch_for, counted, slug};

#[test]
fn a_diff_counts_added_and_removed_lines_not_its_headers() {
    assert_eq!(
        counted("--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n-a\n+b\n+c\n"),
        (2, 1)
    );
}

#[test]
fn a_branch_name_drops_accents_and_symbols_and_stays_short() {
    assert_eq!(
        slug("Frete grátis a partir de $50!"),
        "frete-gratis-a-partir-de-50"
    );
    assert_eq!(slug("ação e\u{301}"), "acao-e");
    let (folder, branch) = branch_for("SHOP 1", "Ship it");
    assert_eq!(
        (folder.as_str(), branch.as_str()),
        ("SHOP-1", "task/shop-1-ship-it")
    );
    assert_eq!(
        slug("Quero que o botão de buscar tarefas funcione no celular"),
        "quero-que-o-botao-de-buscar-tarefas"
    );
    assert_eq!(slug(&"a".repeat(50)).len(), 40);
}
