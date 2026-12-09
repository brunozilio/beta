use std::str::Chars;

const ESC: char = '\u{1b}';

#[derive(Default)]
struct Screen {
    lines: Vec<Vec<char>>,
    row: usize,
    col: usize,
}

pub fn render(text: &str) -> String {
    let mut screen = Screen::default();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            ESC => screen.escape(&mut chars),
            '\n' => screen.move_to(screen.row + 1, 0),
            '\r' => screen.col = 0,
            '\u{8}' => screen.col = screen.col.saturating_sub(1),
            '\t' => screen.put(c),
            c if c.is_control() => {}
            c => screen.put(c),
        }
    }
    screen.text()
}

impl Screen {
    fn put(&mut self, c: char) {
        let col = self.col;
        let line = self.line();
        if line.len() < col {
            line.resize(col, ' ');
        }
        if col < line.len() {
            line[col] = c;
        } else {
            line.push(c);
        }
        self.col += 1;
    }

    fn line(&mut self) -> &mut Vec<char> {
        if self.lines.len() <= self.row {
            self.lines.resize(self.row + 1, Vec::new());
        }
        &mut self.lines[self.row]
    }

    fn move_to(&mut self, row: usize, col: usize) {
        self.row = row;
        self.col = col;
    }

    fn escape(&mut self, chars: &mut Chars) {
        let mut ahead = chars.clone();
        if ahead.next() != Some('[') {
            crate::ansi::skip_sequence(chars);
            return;
        }
        chars.next();
        let (params, end) = csi(chars);
        self.control(end, &params);
    }

    fn control(&mut self, end: char, params: &str) {
        let n = count(params);
        match end {
            'A' => self.row = self.row.saturating_sub(n),
            'B' => self.row += n,
            'C' => self.col += n,
            'D' => self.col = self.col.saturating_sub(n),
            'E' => self.move_to(self.row + n, 0),
            'F' => self.move_to(self.row.saturating_sub(n), 0),
            'G' => self.col = n - 1,
            'K' => self.erase_line(params),
            'J' if params.is_empty() || params == "0" => self.erase_below(),
            _ => {}
        }
    }

    fn erase_line(&mut self, params: &str) {
        let col = self.col;
        let line = self.line();
        match params {
            "1" => line.iter_mut().take(col + 1).for_each(|c| *c = ' '),
            "2" => line.clear(),
            _ => line.truncate(col),
        }
    }

    fn erase_below(&mut self) {
        let col = self.col;
        self.line().truncate(col);
        self.lines.truncate(self.row + 1);
    }

    fn text(&self) -> String {
        let mut out = String::new();
        for (i, line) in self.lines.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            let text: String = line.iter().collect();
            out.push_str(text.trim_end());
        }
        out
    }
}

fn csi(chars: &mut Chars) -> (String, char) {
    let mut params = String::new();
    for c in chars.by_ref() {
        if ('\u{40}'..='\u{7e}').contains(&c) {
            return (params, c);
        }
        params.push(c);
    }
    (params, '\0')
}

fn count(params: &str) -> usize {
    let first = params.split(';').next().unwrap_or("");
    first.parse().unwrap_or(1).max(1)
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn a_carriage_return_overwrites_the_line() {
        assert_eq!(render("10%\r50%\r100% done\n"), "100% done");
        assert_eq!(render("long text\rok\u{1b}[K"), "ok");
    }

    #[test]
    fn cursor_up_redraws_earlier_lines() {
        let frames = "a: Waiting\nb: Waiting\n\u{1b}[2A\u{1b}[2Ka: Pull complete\n\u{1b}[2Kb: Pull complete\nWARNING: ports discarded\n";
        assert_eq!(
            render(frames),
            "a: Pull complete\nb: Pull complete\nWARNING: ports discarded"
        );
    }

    #[test]
    fn a_docker_pull_shows_its_last_frame_and_the_warning() {
        let pull = "1.36: Pulling from library/busybox\r\n\r\n\u{1b}[1A\u{1b}[2K\r821d: Pulling fs layer \r\u{1b}[1B\u{1b}[1A\u{1b}[2K\r821d: Pull complete \r\u{1b}[1B\r\n\u{1b}[1A\u{1b}[2K\rf015: Download complete \r\u{1b}[1BDigest: sha256:73aa\r\nWARNING: Published ports are discarded when using host network mode\r\n";
        assert_eq!(
            render(pull),
            "1.36: Pulling from library/busybox\n821d: Pull complete\nf015: Download complete\nDigest: sha256:73aa\nWARNING: Published ports are discarded when using host network mode"
        );
    }

    #[test]
    fn colours_and_titles_leave_only_text() {
        assert_eq!(render("\u{1b}[31mred\u{1b}[0m \u{1b}]0;t\u{7}x"), "red x");
        assert_eq!(render("ab\u{8}c"), "ac");
    }

    #[test]
    fn moves_past_the_edges_stay_on_the_screen() {
        assert_eq!(render("\u{1b}[5Atop\u{1b}[3Gx"), "tox");
        assert_eq!(render("a\u{1b}[2Bb"), "a\n\n b");
    }
}
