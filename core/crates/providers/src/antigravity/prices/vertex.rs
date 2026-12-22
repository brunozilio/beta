use crate::prices::{Priced, always, dated, flat, from, timed, usd};
use sdk::price::{Dated, Price, Prices};

const CACHE_WRITE_FROM: &str = "2027-01-12";

fn flash() -> Price {
    usd(0.75, 3.75, 0.075, flat(0.0))
}

fn flash_from_2027() -> Dated {
    from("2027-01-01", usd(1.5, 7.5, 0.15, flat(0.0)))
}

fn gemini_4() -> Vec<Dated> {
    vec![
        always(usd(2.0, 10.0, 0.1, flat(0.0))),
        from("2026-12-01", usd(4.0, 20.0, 0.2, flat(0.0))),
    ]
}

fn writes_later(input: f64, output: f64, read: f64, write: f64) -> Vec<Dated> {
    vec![
        always(usd(input, output, read, flat(0.0))),
        from(CACHE_WRITE_FROM, usd(input, output, read, flat(write))),
    ]
}

pub fn vertex() -> Prices {
    let flash_row = || vec![always(flash()), flash_from_2027()];
    Prices(vec![
        dated("gemini-4-neon", writes_later(3.0, 15.0, 0.15, 3.75)),
        dated("gemini-4-carbon", gemini_4()),
        dated("gemini-4-argon", gemini_4()),
        dated("gemini-4-hydrogen", writes_later(1.5, 7.5, 0.075, 1.875)),
        dated("gemini-helium", writes_later(1.5, 7.5, 0.075, 1.875)),
        dated("gemini-3.8-flash", flash_row()),
        dated("gemini-3.7-flash", flash_row()),
        dated("gemini-3.6-flash", flash_row()),
        dated(
            "gemini-3.5-flash",
            vec![always(usd(1.5, 9.0, 0.15, flat(0.0)))],
        ),
        dated(
            "gemini-3.5-flash-lite",
            vec![always(usd(0.3, 2.5, 0.03, flat(0.0)))],
        ),
        dated(
            "gemini-3.1-flash-lite",
            vec![always(usd(0.25, 1.5, 0.025, flat(0.0)))],
        ),
        dated(
            "gemini-3.1-pro-preview",
            vec![always(usd(2.0, 12.0, 0.2, flat(0.0)).over(
                200_000,
                4.0,
                18.0,
                0.4,
                flat(0.0),
            ))],
        ),
    ])
}

pub fn vertex_partners() -> Prices {
    Prices(vec![
        dated(
            "claude-opus-5-5",
            vec![always(usd(4.0, 20.0, 0.2, timed(5.0, 8.0)))],
        ),
        dated(
            "claude-sonnet-5-5",
            vec![always(usd(2.0, 10.0, 0.1, timed(2.5, 4.0)))],
        ),
    ])
}

#[cfg(test)]
mod tests;
