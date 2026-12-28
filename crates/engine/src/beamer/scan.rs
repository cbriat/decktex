//! Reading LaTeX source: comments, commands, braced groups, optional and overlay arguments, and the
//! body of an environment. Works on characters; never panics on unbalanced input (an unclosed
//! group runs to the end).

/// `src` without its comments: a `%` not escaped by `\` hides the rest of its line (the line break
/// stays, as TeX keeps the space a line end gives only when no comment eats it).
pub(super) fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut lines = src.split('\n').peekable();
    while let Some(line) = lines.next() {
        let chars: Vec<char> = line.chars().collect();
        let mut cut = chars.len();
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '\\' => i += 2,
                '%' => {
                    cut = i;
                    break;
                }
                _ => i += 1,
            }
        }
        out.extend(&chars[..cut.min(chars.len())]);
        // A comment at the end of a line also eats the line break (TeX's `%` idiom).
        if lines.peek().is_some() && cut == chars.len() {
            out.push('\n');
        }
    }
    out
}

/// A cursor over characters.
pub(super) struct Scan<'a> {
    pub c: &'a [char],
    pub i: usize,
}

impl<'a> Scan<'a> {
    pub fn new(c: &'a [char]) -> Self {
        Scan { c, i: 0 }
    }

    pub fn eof(&self) -> bool {
        self.i >= self.c.len()
    }

    pub fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    pub fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }

    /// Spaces and tabs, and at most one line break (a blank line ends a paragraph, so it stays).
    pub fn skip_inline_ws(&mut self) {
        let mut breaks = 0;
        while let Some(c) = self.peek() {
            if c == '\n' {
                if breaks == 1 {
                    break;
                }
                breaks += 1;
            } else if !c.is_whitespace() {
                break;
            }
            self.i += 1;
        }
    }

    pub fn starts_with(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(n, ch)| self.c.get(self.i + n) == Some(&ch))
    }

    /// At a `\`: the command's name (letters, then a `*`; or the one character after the
    /// backslash), the cursor after it. `None` elsewhere.
    pub fn command(&mut self) -> Option<String> {
        if self.peek() != Some('\\') {
            return None;
        }
        let start = self.i + 1;
        let mut k = start;
        while self.c.get(k).is_some_and(|c| c.is_ascii_alphabetic() || *c == '@') {
            k += 1;
        }
        if k == start {
            // A control symbol: `\\`, `\{`, `\,`…; a backslash ending the text is passed over.
            let Some(&ch) = self.c.get(start) else {
                self.i = start;
                return Some(String::new());
            };
            self.i = start + 1;
            return Some(ch.to_string());
        }
        if self.c.get(k) == Some(&'*') {
            k += 1;
        }
        self.i = k;
        Some(self.c[start..k].iter().collect())
    }

    /// The text up to the character that closes `open` at depth 0 (braces counted, escaped ones
    /// not), the cursor after it.
    fn balanced(&mut self, open: char, close: char) -> String {
        let start = self.i;
        let mut depth = 0usize;
        let mut brace = 0usize;
        while let Some(c) = self.peek() {
            match c {
                '\\' => {
                    self.i += 2;
                    continue;
                }
                '{' if open != '{' => brace += 1,
                '}' if open != '{' => brace = brace.saturating_sub(1),
                _ => {}
            }
            if c == open && brace == 0 && open != close {
                depth += 1;
            } else if c == close && (brace == 0 || open == '{') {
                if depth == 0 {
                    let s: String = self.c[start..self.i].iter().collect();
                    self.i += 1;
                    return s;
                }
                depth -= 1;
            }
            self.i += 1;
        }
        self.c[start.min(self.c.len())..].iter().collect()
    }

    /// A `{…}` group after optional white space: its inside.
    pub fn group(&mut self) -> Option<String> {
        let save = self.i;
        self.skip_ws();
        if self.peek() != Some('{') {
            self.i = save;
            return None;
        }
        self.i += 1;
        Some(self.balanced('{', '}'))
    }

    /// A `[…]` argument after optional white space (not across a blank line): its inside.
    pub fn optional(&mut self) -> Option<String> {
        let save = self.i;
        self.skip_inline_ws();
        if self.peek() != Some('[') {
            self.i = save;
            return None;
        }
        self.i += 1;
        Some(self.balanced('[', ']'))
    }

    /// A `<…>` overlay specification right after the command: its inside.
    pub fn angle(&mut self) -> Option<String> {
        let save = self.i;
        self.skip_inline_ws();
        if self.peek() != Some('<') {
            self.i = save;
            return None;
        }
        self.i += 1;
        let start = self.i;
        while let Some(c) = self.peek() {
            if c == '>' {
                let s: String = self.c[start..self.i].iter().collect();
                self.i += 1;
                return Some(s);
            }
            if c == '\n' || c == '{' || c == '}' {
                break;
            }
            self.i += 1;
        }
        self.i = save;
        None
    }

    /// A `(…)` argument (textpos places): its inside.
    pub fn paren(&mut self) -> Option<String> {
        let save = self.i;
        self.skip_ws();
        if self.peek() != Some('(') {
            self.i = save;
            return None;
        }
        self.i += 1;
        Some(self.balanced('(', ')'))
    }

    /// A macro argument: a group's inside, else the next command or character.
    pub fn arg(&mut self) -> Option<String> {
        if let Some(g) = self.group() {
            return Some(g);
        }
        self.skip_ws();
        if self.peek() == Some('\\') {
            let start = self.i;
            self.command()?;
            return Some(self.c[start..self.i].iter().collect());
        }
        let ch = self.peek()?;
        self.i += 1;
        Some(ch.to_string())
    }

    /// After `\begin{name}` (and its arguments): the body up to the matching `\end{name}`, the
    /// cursor after it. Nested environments of the same name are counted.
    pub fn env_body(&mut self, name: &str) -> String {
        let begin: Vec<char> = format!("\\begin{{{name}}}").chars().collect();
        let end: Vec<char> = format!("\\end{{{name}}}").chars().collect();
        let start = self.i;
        let mut depth = 0usize;
        while self.i < self.c.len() {
            if self.c[self.i..].starts_with(&end) {
                if depth == 0 {
                    let s: String = self.c[start..self.i].iter().collect();
                    self.i += end.len();
                    return s;
                }
                depth -= 1;
                self.i += end.len();
                continue;
            }
            if self.c[self.i..].starts_with(&begin) {
                depth += 1;
                self.i += begin.len();
                continue;
            }
            if self.c[self.i] == '\\' {
                self.i += 2;
                continue;
            }
            self.i += 1;
        }
        self.c[start.min(self.c.len())..].iter().collect()
    }

    /// The text from `start` to the cursor.
    pub fn since(&self, start: usize) -> String {
        self.c[start.min(self.c.len())..self.i.min(self.c.len())].iter().collect()
    }
}

/// The largest step number an overlay specification names (`2-` → 2, `1,3-5` → 5).
pub(super) fn max_step(spec: &str) -> u32 {
    spec.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<u32>().ok()).max().unwrap_or(0)
}

/// Whether an overlay specification shows step `n` (`+` and `.` relative specifications count as
/// shown, as do ones that cannot be read).
pub(super) fn shows(spec: &str, n: u32) -> bool {
    let spec = spec.trim();
    if spec.is_empty() || spec.contains('+') || spec.contains('.') {
        return true;
    }
    let spec = spec.split('|').next_back().unwrap_or(spec);
    spec.split(',').any(|part| {
        let part = part.trim();
        match part.split_once('-') {
            Some((a, b)) => {
                let lo = a.trim().parse::<u32>().unwrap_or(1);
                let hi = b.trim().parse::<u32>().unwrap_or(u32::MAX);
                (lo..=hi).contains(&n)
            }
            None => part.parse::<u32>().map_or(true, |k| k == n),
        }
    })
}
