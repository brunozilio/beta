use super::{openai, sol_promotion};

#[test]
fn the_sol_promotion_ends_on_the_first_of_december() {
    let prices = openai();
    let input = |day: &str| prices.on("gpt-5.6-sol", day).map(|price| price.rates.input);
    assert_eq!(input("2026-11-30"), Some(sol_promotion().rates.input));
    assert_eq!(input("2026-12-01"), Some(5.0));
}
