use crate::Rule;
use crate::text::line_end;

pub(crate) fn scan(text: &str) -> Vec<(Rule, usize)> {
    let mut found = Vec::new();
    if !needs_a_closer_look(text) {
        return found;
    }
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                found.push((Rule::RustComment, at));
                at = line_end(bytes, at);
            }
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                found.push((Rule::RustComment, at));
                at = block_end(bytes, at);
            }
            b'"' => at = string_end(bytes, at),
            b'\'' => at = character_end(bytes, at),
            byte if is_word(byte) => {
                let start = at;
                at = word_end(bytes, at);
                match &bytes[start..at] {
                    b"unsafe" => found.push((Rule::UnsafeCode, start)),
                    b"r" | b"br" | b"cr" => at = after_raw_prefix(bytes, at),
                    _ => {}
                }
            }
            _ => at += 1,
        }
    }
    found
}

fn needs_a_closer_look(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0;
    while let Some(next) = text[at..].find('/') {
        at += next + 1;
        if matches!(bytes.get(at), Some(b'/' | b'*')) {
            return true;
        }
    }
    text.contains("unsafe")
}

fn is_word(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric() || !byte.is_ascii()
}

fn word_end(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && is_word(bytes[at]) {
        at += 1;
    }
    at
}

fn block_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start + 2;
    let mut depth = 1;
    while at < bytes.len() && depth > 0 {
        match (bytes[at], bytes.get(at + 1)) {
            (b'/', Some(b'*')) => {
                depth += 1;
                at += 2;
            }
            (b'*', Some(b'/')) => {
                depth -= 1;
                at += 2;
            }
            _ => at += 1,
        }
    }
    at
}

fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

fn character_end(bytes: &[u8], start: usize) -> usize {
    let mut at = start + 1;
    let Some(first) = bytes.get(at) else {
        return at;
    };
    if *first == b'\\' {
        while at < bytes.len() && bytes[at] != b'\n' {
            match bytes[at] {
                b'\\' => at += 2,
                b'\'' => return at + 1,
                _ => at += 1,
            }
        }
        return at;
    }
    let width = match first {
        0xf0.. => 4,
        0xe0.. => 3,
        0xc0.. => 2,
        _ => 1,
    };
    if !matches!(first, b'\'' | b'\n') && bytes.get(at + width) == Some(&b'\'') {
        at + width + 1
    } else {
        at
    }
}

fn after_raw_prefix(bytes: &[u8], start: usize) -> usize {
    let hashes = bytes[start..].iter().take_while(|byte| **byte == b'#').count();
    let open = start + hashes;
    if bytes.get(open) == Some(&b'"') {
        let mut at = open + 1;
        while at < bytes.len() {
            if bytes[at] == b'"'
                && bytes.len() - at > hashes
                && bytes[at + 1..at + 1 + hashes].iter().all(|byte| *byte == b'#')
            {
                return at + 1 + hashes;
            }
            at += 1;
        }
        return at;
    }
    if hashes == 1 {
        return word_end(bytes, open);
    }
    start
}
