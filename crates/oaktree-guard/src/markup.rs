use crate::text::find;

pub(crate) fn comments(text: &str) -> Vec<usize> {
    let mut found = Vec::new();
    if !text.contains("<!--") && !text.contains("/*") {
        return found;
    }
    let bytes = text.as_bytes();
    let mut at = find(text, 0, "<");
    while at < bytes.len() {
        let rest = &bytes[at..];
        if rest.starts_with(b"<!--") {
            found.push(at);
            at = after(text, at + 4, "-->");
        } else if rest.starts_with(b"<![CDATA[") {
            at = after(text, at, "]]>");
        } else if rest.starts_with(b"<?") {
            at = after(text, at, "?>");
        } else if rest.get(1).is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'!') {
            at = tag(text, at, &mut found);
        } else {
            at += 1;
        }
        at = find(text, at, "<");
    }
    found
}

fn after(text: &str, from: usize, close: &str) -> usize {
    (find(text, from, close) + close.len()).min(text.len())
}

fn tag(text: &str, start: usize, found: &mut Vec<usize>) -> usize {
    let bytes = text.as_bytes();
    let mut at = start + 1;
    while at < bytes.len() && !matches!(bytes[at], b' ' | b'\t' | b'\r' | b'\n' | b'/' | b'>') {
        at += 1;
    }
    let name = local_name(&text[start + 1..at]);
    let is_declaration = bytes[start + 1] == b'!';
    let mut word = at;
    let mut attribute = "";
    while at < bytes.len() {
        match bytes[at] {
            b'>' => break,
            b'[' if is_declaration => return at + 1,
            b'"' | b'\'' => {
                let close = if bytes[at] == b'"' { "\"" } else { "'" };
                let end = find(text, at + 1, close);
                if attribute.eq_ignore_ascii_case("style") {
                    style(text, at + 1, end, found);
                }
                attribute = "";
                at = (end + 1).min(bytes.len());
                word = at;
            }
            b'=' => {
                attribute = text[word..at].trim();
                at += 1;
            }
            b' ' | b'\t' | b'\r' | b'\n' => {
                at += 1;
                if bytes.get(at).is_some_and(|next| !matches!(next, b' ' | b'\t' | b'\r' | b'\n' | b'=')) {
                    word = at;
                }
            }
            _ => at += 1,
        }
    }
    let inside = (at + 1).min(bytes.len());
    if bytes[at - 1] == b'/' {
        return inside;
    }
    if name.eq_ignore_ascii_case("style") {
        let end = closing_tag(text, inside, name);
        style(text, inside, end, found);
        return end;
    }
    if name.eq_ignore_ascii_case("script") {
        return closing_tag(text, inside, name);
    }
    inside
}

fn local_name(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn closing_tag(text: &str, from: usize, name: &str) -> usize {
    let mut at = find(text, from, "</");
    while at < text.len() {
        let end = text[at + 2..]
            .find(|next: char| next == '>' || next.is_whitespace())
            .map_or(text.len(), |end| at + 2 + end);
        if local_name(&text[at + 2..end]).eq_ignore_ascii_case(name) {
            return at;
        }
        at = find(text, at + 2, "</");
    }
    text.len()
}

fn style(text: &str, from: usize, to: usize, found: &mut Vec<usize>) {
    let bytes = text.as_bytes();
    let mut at = from;
    while at < to {
        let rest = &bytes[at..to];
        if rest.starts_with(b"/*") {
            found.push(at);
            at = after(text, at + 2, "*/");
        } else if rest.starts_with(b"<!--") {
            found.push(at);
            at = after(text, at + 4, "-->");
        } else if matches!(rest[0], b'"' | b'\'') {
            at = style_string_end(bytes, at);
        } else if rest.len() > 4 && rest[..4].eq_ignore_ascii_case(b"url(") {
            at = unquoted_address_end(bytes, at + 4);
        } else {
            at += 1;
        }
    }
}

fn style_string_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'\n' => return at,
            byte if byte == bytes[start] => return at + 1,
            _ => at += 1,
        }
    }
    at
}

fn unquoted_address_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start;
    while at < bytes.len() && !matches!(bytes[at], b')' | b'"' | b'\'' | b'\n') {
        at += 1;
    }
    at
}
