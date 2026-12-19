use encoding::qr;

const QUIET: usize = 2;
const DARK: u8 = 16;
const LIGHT: u8 = 231;
const RESET: &str = "\u{1b}[0m";

pub fn lines(text: &str) -> Result<Vec<String>, String> {
    let code = qr::encode(text.as_bytes())?;
    let side = code.size + 2 * QUIET;
    let dark = |x: usize, y: usize| x >= QUIET && y >= QUIET && code.dark(x - QUIET, y - QUIET);
    let colour = |is_dark: bool| if is_dark { DARK } else { LIGHT };
    let rows = (0..side).step_by(2).map(|y| {
        let cells = (0..side).map(|x| {
            let (top, bottom) = (colour(dark(x, y)), colour(y + 1 < side && dark(x, y + 1)));
            format!("\u{1b}[38;5;{top};48;5;{bottom}m▀")
        });
        format!("{}{RESET}", cells.collect::<String>())
    });
    Ok(rows.collect())
}

#[cfg(test)]
mod tests;
