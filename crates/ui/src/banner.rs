const BLOCK: &str = "██";
const GAP: &str = "  ";

fn glyph(letter: char) -> Option<&'static str> {
    let rows = match letter {
        'a' => "..../.###/#..#/#..#/.###/....",
        'b' => "#.../###./#..#/#..#/###./....",
        'c' => "..../.###/#.../#.../.###/....",
        'd' => "...#/.###/#..#/#..#/.###/....",
        'e' => "..../.##./####/#.../.###/....",
        'f' => "..##/.#../###./.#../.#../....",
        'g' => "..../.###/#..#/.###/...#/###.",
        'h' => "#.../###./#..#/#..#/#..#/....",
        'i' => "#/./#/#/#/.",
        'j' => "..#/.../..#/..#/..#/##.",
        'k' => "#.../#..#/###./#.#./#..#/....",
        'l' => "#./#./#./#./.#/..",
        'm' => "...../####./#.#.#/#.#.#/#.#.#/.....",
        'n' => "..../###./#..#/#..#/#..#/....",
        'o' => "..../.##./#..#/#..#/.##./....",
        'p' => "..../###./#..#/#..#/###./#...",
        'q' => "..../.###/#..#/#..#/.###/...#",
        'r' => "..../#.##/##../#.../#.../....",
        's' => "..../.###/##../..##/###./....",
        't' => ".#../####/.#../.#../..##/....",
        'u' => "..../#..#/#..#/#..#/.###/....",
        'v' => "...../#...#/#...#/.#.#./..#../.....",
        'w' => "...../#...#/#.#.#/#.#.#/.#.#./.....",
        'x' => "..../#..#/.##./.##./#..#/....",
        'y' => "..../#..#/#..#/.###/...#/###.",
        'z' => "..../####/..#./.#../####/....",
        _ => return None,
    };
    Some(rows)
}

fn painted(row: &str) -> String {
    row.chars()
        .map(|pixel| if pixel == '#' { BLOCK } else { GAP })
        .collect()
}

pub fn lines(word: &str) -> Option<Vec<String>> {
    let glyphs: Vec<Vec<&str>> = word
        .chars()
        .map(|letter| Some(glyph(letter)?.split('/').collect()))
        .collect::<Option<_>>()?;
    let height = glyphs.first()?.len();
    let row = |at: usize| {
        let parts: Vec<String> = glyphs.iter().map(|rows| painted(rows[at])).collect();
        parts.join(GAP).trim_end().to_string()
    };
    let mut shown: Vec<String> = (0..height).map(row).collect();
    while shown.last().is_some_and(String::is_empty) {
        shown.pop();
    }
    Some(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_six_rows_of_one_width() {
        for letter in 'a'..='z' {
            let rows: Vec<&str> = glyph(letter).unwrap().split('/').collect();
            assert_eq!(rows.len(), 6, "{letter}");
            assert!(
                rows.iter().all(|row| row.len() == rows[0].len()),
                "{letter}"
            );
        }
    }

    #[test]
    fn a_word_is_drawn_in_blocks_without_an_empty_last_row() {
        let shown = lines("beta").unwrap();
        assert_eq!(shown.len(), 5);
        assert_eq!(shown[0], format!("██{}██", " ".repeat(20)));
        assert!(shown[1].starts_with("██████    "));
    }

    #[test]
    fn a_word_with_a_letter_the_font_lacks_is_not_drawn() {
        assert_eq!(lines("beta-2"), None);
        assert_eq!(lines(""), None);
    }
}
