use super::theme::clip;

pub const ENTER: &str = "\x1b[?1049h\x1b[?25l\x1b[?1000h\x1b[?1002h\x1b[?1006h\x1b[>1u";
pub const LEAVE: &str = "\x1b[<u\x1b[?1006l\x1b[?1002l\x1b[?1000l\x1b[?25h\x1b[?1049l";
const HIDE_CURSOR: &str = "\x1b[?25l";
const SHOW_CURSOR: &str = "\x1b[?25h";
const SYNC_ON: &str = "\x1b[?2026h";
const SYNC_OFF: &str = "\x1b[?2026l";

#[derive(Debug)]
pub struct Screen {
    columns: usize,
    rows: usize,
    shown: Vec<String>,
    cursor: Option<(usize, usize)>,
}

impl Screen {
    pub fn new(columns: usize, rows: usize) -> Screen {
        Screen {
            columns,
            rows,
            shown: Vec::new(),
            cursor: None,
        }
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn resize(&mut self, columns: usize, rows: usize) {
        if (columns, rows) != (self.columns, self.rows) {
            self.columns = columns;
            self.rows = rows;
            self.shown.clear();
        }
    }

    pub fn redraw(&mut self, columns: usize, rows: usize) {
        self.columns = columns;
        self.rows = rows;
        self.shown.clear();
        self.cursor = None;
    }

    pub fn render(&mut self, frame: &[String], cursor: Option<(usize, usize)>) -> String {
        let mut out = String::new();
        self.shown.resize(self.rows, "\n".to_string());
        for (row, shown) in self.shown.iter_mut().enumerate() {
            let line = frame
                .get(row)
                .map_or(String::new(), |l| clip(l, self.columns));
            if *shown != line {
                out.push_str(&format!("\x1b[{};1H\x1b[2K{line}", row + 1));
                *shown = line;
            }
        }
        if out.is_empty() && cursor == self.cursor {
            return out;
        }
        self.cursor = cursor;
        let place = match cursor {
            Some((row, column)) => format!("\x1b[{};{}H{SHOW_CURSOR}", row + 1, column + 1),
            None => String::new(),
        };
        format!("{SYNC_ON}{HIDE_CURSOR}{out}{place}{SYNC_OFF}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    fn draw(screen: &mut Screen, items: &[&str]) -> String {
        screen
            .render(&lines(items), None)
            .replace(SYNC_ON, "")
            .replace(SYNC_OFF, "")
            .replace(HIDE_CURSOR, "")
    }

    #[test]
    fn first_frame_draws_every_row() {
        let mut screen = Screen::new(80, 2);
        assert_eq!(
            draw(&mut screen, &["a", "b"]),
            "\x1b[1;1H\x1b[2Ka\x1b[2;1H\x1b[2Kb"
        );
    }

    #[test]
    fn next_frame_draws_only_the_rows_that_changed() {
        let mut screen = Screen::new(80, 3);
        draw(&mut screen, &["a", "b", "c"]);
        assert_eq!(draw(&mut screen, &["a", "x", "c"]), "\x1b[2;1H\x1b[2Kx");
        assert_eq!(draw(&mut screen, &["a", "x", "c"]), "");
    }

    #[test]
    fn changed_rows_are_sent_as_one_synchronized_update() {
        let mut screen = Screen::new(80, 1);
        let codes = screen.render(&lines(&["a"]), None);
        assert!(codes.starts_with(SYNC_ON) && codes.ends_with(SYNC_OFF));
    }

    #[test]
    fn cursor_is_placed_after_the_rows_and_only_when_it_moves() {
        let mut screen = Screen::new(80, 2);
        let first = screen.render(&lines(&["a", "b"]), Some((1, 4)));
        assert!(first.ends_with(&format!("\x1b[2;5H{SHOW_CURSOR}{SYNC_OFF}")));
        assert_eq!(screen.render(&lines(&["a", "b"]), Some((1, 4))), "");
        let moved = screen.render(&lines(&["a", "b"]), Some((1, 5)));
        assert_eq!(
            moved,
            format!("{SYNC_ON}{HIDE_CURSOR}\x1b[2;6H{SHOW_CURSOR}{SYNC_OFF}")
        );
        let hidden = screen.render(&lines(&["a", "b"]), None);
        assert_eq!(hidden, format!("{SYNC_ON}{HIDE_CURSOR}{SYNC_OFF}"));
    }

    #[test]
    fn rows_missing_from_the_frame_are_blanked() {
        let mut screen = Screen::new(80, 2);
        draw(&mut screen, &["a", "b"]);
        assert_eq!(draw(&mut screen, &["a"]), "\x1b[2;1H\x1b[2K");
    }

    #[test]
    fn rows_are_cut_to_the_columns() {
        let mut screen = Screen::new(5, 1);
        assert_eq!(draw(&mut screen, &["abcdefgh"]), "\x1b[1;1H\x1b[2Kabcd…");
    }

    #[test]
    fn resizing_redraws_everything() {
        let mut screen = Screen::new(80, 1);
        draw(&mut screen, &["a"]);
        screen.resize(80, 1);
        assert_eq!(draw(&mut screen, &["a"]), "");
        screen.resize(40, 2);
        assert_eq!((screen.columns(), screen.rows()), (40, 2));
        assert_eq!(
            draw(&mut screen, &["a"]),
            "\x1b[1;1H\x1b[2Ka\x1b[2;1H\x1b[2K"
        );
    }
}
