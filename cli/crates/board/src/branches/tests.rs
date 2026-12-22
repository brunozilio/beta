use super::{branch_for, slug};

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
