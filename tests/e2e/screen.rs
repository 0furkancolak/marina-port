/// Just enough of a terminal to know what is on the screen. The program only redraws the characters
/// that changed, so its raw output cannot be searched for text.
pub struct Screen {
    cells: Vec<Vec<char>>,
    row: usize,
    column: usize,
    /// The start of an escape sequence or character whose end has not arrived yet.
    pending: Vec<u8>,
}

impl Screen {
    pub fn new(rows: u16, columns: u16) -> Self {
        let cells = vec![vec![' '; columns.into()]; rows.into()];
        Screen { cells, row: 0, column: 0, pending: Vec::new() }
    }

    pub fn text(&self) -> String {
        self.cells.iter().map(|row| row.iter().collect::<String>().trim_end().to_owned() + "\n").collect()
    }

    pub fn write(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
        let input = std::mem::take(&mut self.pending);
        let valid_length = match std::str::from_utf8(&input) {
            Ok(text) => text.len(),
            Err(error) => error.valid_up_to(),
        };
        let mut rest = std::str::from_utf8(&input[..valid_length]).unwrap();
        while let Some(c) = rest.chars().next() {
            if c != '\u{1b}' {
                self.put(c);
                rest = &rest[c.len_utf8()..];
            } else if let Some(end) = escape_end(rest) {
                self.escape(&rest[..end]);
                rest = &rest[end..];
            } else {
                break;
            }
        }
        self.pending = [rest.as_bytes(), &input[valid_length..]].concat();
    }

    fn put(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        if let Some(cell) = self.cells.get_mut(self.row).and_then(|row| row.get_mut(self.column)) {
            *cell = c;
        }
        self.column += 1;
    }

    /// Only "move the cursor" and "clear the screen" change where text ends up.
    fn escape(&mut self, sequence: &str) {
        if let Some(position) = sequence.strip_prefix("\u{1b}[").and_then(|rest| rest.strip_suffix('H')) {
            let mut numbers = position.split(';').map(|number| number.parse().unwrap_or(1));
            self.row = numbers.next().unwrap_or(1) - 1;
            self.column = numbers.next().unwrap_or(1) - 1;
        } else if sequence == "\u{1b}[2J" {
            self.cells.iter_mut().flatten().for_each(|cell| *cell = ' ');
        }
    }
}

/// Where the escape sequence at the start of `text` ends, or `None` when it is incomplete.
fn escape_end(text: &str) -> Option<usize> {
    let parameters = text.strip_prefix("\u{1b}[")?;
    let last = parameters.find(|c: char| ('@'..='~').contains(&c))?;
    Some("\u{1b}[".len() + last + 1)
}
