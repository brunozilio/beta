use super::named;

#[test]
fn the_terminal_title_is_the_brand_then_the_session_name() {
    let brand = toolbox::brand::title();
    assert_eq!(named(""), brand);
    assert_eq!(named("  "), brand);
    assert_eq!(named("Kiro sign-in"), format!("{brand} · Kiro sign-in"));
}
