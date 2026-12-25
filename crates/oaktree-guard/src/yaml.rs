use crate::text::{is_blank, line_end};

pub(crate) fn comments(text: &str) -> Vec<usize> {
    if !text.contains('#') {
        return Vec::new();
    }
    let mut scanner = Scanner {
        bytes: text.as_bytes(),
        at: 0,
        spot: Spot::Fresh,
        flow: 0,
        node: None,
        parents: Vec::new(),
        found: Vec::new(),
    };
    scanner.start_line();
    while scanner.at < scanner.bytes.len() {
        scanner.step();
    }
    scanner.found
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Spot {
    Fresh,
    Plain,
    Closed,
}

struct Scanner<'a> {
    bytes: &'a [u8],
    at: usize,
    spot: Spot,
    flow: usize,
    node: Option<usize>,
    parents: Vec<usize>,
    found: Vec<usize>,
}

impl Scanner<'_> {
    fn step(&mut self) {
        let byte = self.bytes[self.at];
        match byte {
            b'\n' => {
                self.at += 1;
                self.start_line();
            }
            b' ' | b'\t' | b'\r' => self.at += 1,
            b'#' if self.spot != Spot::Plain || self.after_space() => {
                self.found.push(self.at);
                self.at = line_end(self.bytes, self.at);
                self.spot = Spot::Fresh;
            }
            _ => match self.spot {
                Spot::Fresh => self.fresh(byte),
                Spot::Plain => self.plain(byte),
                Spot::Closed => self.closed(byte),
            },
        }
    }

    fn start_line(&mut self) {
        let start = self.at;
        let indent = self.indent(start);
        if is_blank(self.bytes.get(start + indent)) || self.flow > 0 {
            return;
        }
        if self.is_document_mark(start) {
            self.spot = Spot::Fresh;
            self.node = None;
            self.parents.clear();
            self.at += 3;
            return;
        }
        let is_deeper = self.parents.last().is_none_or(|parent| indent > *parent);
        if self.spot == Spot::Plain && is_deeper {
            return;
        }
        self.spot = Spot::Fresh;
        if self.bytes[start + indent] == b'#' {
            return;
        }
        self.node = None;
        while self.parents.last().is_some_and(|parent| *parent >= indent) {
            self.parents.pop();
        }
    }

    fn fresh(&mut self, byte: u8) {
        let next = self.bytes.get(self.at + 1);
        match byte {
            b'-' | b'?' | b':' if is_blank(next) || (byte != b'-' && self.ends_flow_item(next)) => {
                if self.flow == 0 {
                    let column = self.node.take().unwrap_or_else(|| self.column());
                    self.parents.push(column);
                }
                self.at += 1;
            }
            b'"' | b'\'' => {
                self.begin_node();
                self.at = quoted_end(self.bytes, self.at);
                self.spot = Spot::Closed;
            }
            b'[' | b'{' => {
                self.begin_node();
                self.flow += 1;
                self.at += 1;
            }
            b']' | b'}' if self.flow > 0 => {
                self.flow -= 1;
                self.at += 1;
                self.spot = Spot::Closed;
            }
            b',' if self.flow > 0 => self.at += 1,
            b'!' | b'&' | b'*' => {
                self.begin_node();
                while !is_blank(self.bytes.get(self.at))
                    && !self.ends_flow_item(self.bytes.get(self.at))
                {
                    self.at += 1;
                }
                if byte == b'*' {
                    self.spot = Spot::Closed;
                }
            }
            b'|' | b'>' if self.flow == 0 && self.is_block_header() => self.block(),
            _ => {
                self.begin_node();
                self.at += 1;
                self.spot = Spot::Plain;
            }
        }
    }

    fn plain(&mut self, byte: u8) {
        let next = self.bytes.get(self.at + 1);
        if byte == b':' && (is_blank(next) || self.ends_flow_item(next)) {
            self.end_key();
        } else if self.ends_flow_item(Some(&byte)) {
            self.spot = Spot::Fresh;
        } else {
            self.at += 1;
        }
    }

    fn closed(&mut self, byte: u8) {
        if byte == b':' && (self.flow > 0 || is_blank(self.bytes.get(self.at + 1))) {
            self.end_key();
        } else if self.ends_flow_item(Some(&byte)) {
            self.spot = Spot::Fresh;
        } else {
            self.at += 1;
            self.spot = Spot::Plain;
        }
    }

    fn end_key(&mut self) {
        if self.flow == 0 {
            let column = self.node.take().unwrap_or_else(|| self.column());
            self.parents.push(column);
        }
        self.at += 1;
        self.spot = Spot::Fresh;
    }

    fn begin_node(&mut self) {
        if self.node.is_none() {
            self.node = Some(self.column());
        }
    }

    fn block(&mut self) {
        let header = &self.bytes[self.at..line_end(self.bytes, self.at)];
        let given = header
            .iter()
            .take(3)
            .find(|byte| byte.is_ascii_digit())
            .map(|digit| usize::from(digit - b'0') + self.parents.last().map_or(0, |parent| *parent));
        if let Some(comment) = header.iter().position(|byte| *byte == b'#') {
            self.found.push(self.at + comment);
        }
        let lowest = self.parents.last().map_or(0, |parent| parent + 1);
        let mut inside = given;
        self.at = self.next_line(self.at);
        while self.at < self.bytes.len() {
            let indent = self.indent(self.at);
            let mut first = self.at + indent;
            while matches!(self.bytes.get(first), Some(b' ' | b'\t' | b'\r')) {
                first += 1;
            }
            if !matches!(self.bytes.get(first), None | Some(b'\n')) {
                let wanted = *inside.get_or_insert(indent.max(lowest));
                if indent < wanted || self.is_document_mark(self.at) {
                    break;
                }
                if self.bytes[first] == b'#' {
                    self.found.push(first);
                }
            }
            self.at = self.next_line(self.at);
        }
        self.spot = Spot::Fresh;
        if self.at < self.bytes.len() {
            self.start_line();
        }
    }

    fn is_block_header(&self) -> bool {
        let mut at = self.at + 1;
        while matches!(self.bytes.get(at), Some(b'+' | b'-' | b'1'..=b'9')) {
            at += 1;
        }
        at <= self.at + 3 && is_blank(self.bytes.get(at))
    }

    fn is_document_mark(&self, at: usize) -> bool {
        let is_line_start = at == 0 || self.bytes[at - 1] == b'\n';
        let rest = &self.bytes[at..];
        is_line_start
            && (rest.starts_with(b"---") || rest.starts_with(b"..."))
            && is_blank(rest.get(3))
    }

    fn ends_flow_item(&self, byte: Option<&u8>) -> bool {
        self.flow > 0 && matches!(byte, Some(b',' | b'[' | b']' | b'{' | b'}'))
    }

    fn after_space(&self) -> bool {
        self.at == 0 || is_blank(self.bytes.get(self.at - 1))
    }

    fn next_line(&self, at: usize) -> usize {
        (line_end(self.bytes, at) + 1).min(self.bytes.len())
    }

    fn indent(&self, line: usize) -> usize {
        self.bytes[line..].iter().take_while(|byte| **byte == b' ').count()
    }

    fn column(&self) -> usize {
        self.bytes[..self.at]
            .iter()
            .rev()
            .take_while(|byte| **byte != b'\n')
            .count()
    }
}

fn quoted_end(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut at = start + 1;
    while at < bytes.len() {
        if bytes[at] == b'\\' && quote == b'"' {
            at += 2;
        } else if bytes[at] != quote {
            at += 1;
        } else if quote == b'\'' && bytes.get(at + 1) == Some(&quote) {
            at += 2;
        } else {
            return at + 1;
        }
    }
    bytes.len()
}
