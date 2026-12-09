use super::{Priced, always, dated, flat, from, usd};
use sdk::price::{Dated, Price, Prices, SearchUnit};

pub const GEMINI_PRICE_DATE: &str = "2026-11-30";
const PER_QUERY: f64 = 0.014;
const PER_GROUNDED_PROMPT: f64 = 0.035;

fn gemini(price: Price) -> Price {
    price.searched(PER_QUERY, SearchUnit::Query)
}

fn prompted(price: Price) -> Price {
    price.searched(PER_GROUNDED_PROMPT, SearchUnit::Prompt)
}

fn base(input: f64, output: f64, read: f64) -> Price {
    usd(input, output, read, flat(0.0))
}

fn gemini_4_split() -> Vec<Dated> {
    vec![
        always(gemini(base(2.0, 10.0, 0.1))),
        from("2026-12-01", gemini(base(4.0, 20.0, 0.2))),
    ]
}

fn flash_split() -> Vec<Dated> {
    vec![
        always(gemini(base(0.75, 3.75, 0.075))),
        from("2027-01-01", gemini(base(1.5, 7.5, 0.15))),
    ]
}

fn pro_preview() -> Vec<Dated> {
    vec![always(gemini(base(2.0, 12.0, 0.2).over(
        200_000,
        4.0,
        18.0,
        0.4,
        flat(0.0),
    )))]
}

pub fn gemini_api() -> Prices {
    let flash_2027 = || from("2027-01-01", gemini(base(1.5, 7.5, 0.15)));
    let lite = || gemini(base(0.3, 2.5, 0.03));
    Prices(vec![
        dated("gemini-4-neon", vec![always(gemini(base(3.0, 15.0, 0.15)))]),
        dated("gemini-4-carbon", gemini_4_split()),
        dated("gemini-4-argon", gemini_4_split()),
        dated(
            "gemini-4-hydrogen",
            vec![always(gemini(base(1.5, 7.5, 0.075)))],
        ),
        dated("gemini-3.8-flash", flash_split()),
        dated("gemini-3.6-flash", flash_split()),
        dated("gemini-3.5-flash-lite", vec![always(lite())]),
        dated(
            "gemini-3.1-flash-lite",
            vec![always(gemini(base(0.25, 1.5, 0.025).heard(0.5, 0.05)))],
        ),
        dated("gemini-3.1-pro-preview", pro_preview()),
        dated("gemini-3.1-pro-preview-customtools", pro_preview()),
        dated(
            "gemini-3-flash-preview",
            vec![always(gemini(base(0.5, 3.0, 0.05).heard(1.0, 0.1)))],
        ),
        dated(
            "gemini-2.5-pro",
            vec![
                always(prompted(base(1.25, 10.0, 0.125).over(
                    200_000,
                    2.5,
                    15.0,
                    0.25,
                    flat(0.0),
                ))),
                from("2026-12-01", gemini(base(0.75, 3.75, 0.075))),
                flash_2027(),
            ],
        ),
        dated(
            "gemini-2.5-flash",
            vec![
                always(prompted(base(0.3, 2.5, 0.03).heard(1.0, 0.1))),
                from("2026-12-01", lite()),
            ],
        ),
        dated(
            "gemini-2.5-flash-lite",
            vec![always(prompted(base(0.1, 0.4, 0.01).heard(0.3, 0.03)))],
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::gemini_api;
    use sdk::price::SearchUnit;

    #[test]
    fn grounded_search_is_billed_per_query_or_per_prompt_by_model() {
        let prices = gemini_api();
        let per = |model: &str| {
            prices
                .on(model, "2026-11-30")
                .and_then(|price| price.search)
                .map(|search| search.per)
        };
        assert_eq!(per("gemini-3.8-flash"), Some(SearchUnit::Query));
        assert_eq!(per("gemini-2.5-pro"), Some(SearchUnit::Prompt));
        assert_eq!(
            prices
                .on("gemini-2.5-pro", "2026-12-02")
                .map(|price| price.rates.input),
            Some(0.75)
        );
    }
}
