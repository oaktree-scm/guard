use std::fs;
use std::path::{Path, PathBuf};

const FORBIDDEN_EXTENSIONS: &[&str] = &[
    "py", "pyi", "pyw", "pyx", "pxd", "pyc", "pyo", "ipynb", "sh", "bash", "zsh", "js", "mjs",
    "cjs", "ts", "tsx", "rb", "pl",
];

const FORBIDDEN_FILENAMES: &[&str] = &[
    "pyproject.toml",
    "requirements.txt",
    "requirements-dev.txt",
    "Pipfile",
    "Pipfile.lock",
    "poetry.lock",
    "uv.lock",
    "setup.py",
    "setup.cfg",
    "tox.ini",
    ".python-version",
    "package.json",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ViolationKind {
    LineComment,
    BlockComment,
    UnsafeToken,
    ForbiddenPythonOrScriptFile,
    ForbiddenInterpreterShebang,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HygieneViolation {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub kind: ViolationKind,
    pub detail: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HygieneReport {
    pub scanned_files: usize,
    pub rust_files: usize,
    pub scanned_bytes: u64,
    pub violations: Vec<HygieneViolation>,
}

impl HygieneReport {
    pub fn is_clean(&self) -> bool {
        self.violations.is_empty()
    }

    pub fn format_compiler_diagnostics(&self) -> String {
        let mut out = String::new();
        for v in &self.violations {
            use std::fmt::Write as _;
            let _ = writeln!(
                &mut out,
                "{}:{}:{}: hygiene policy violation ({:?}): {}",
                v.path.display(),
                v.line,
                v.column,
                v.kind,
                v.detail
            );
        }
        out
    }
}

pub fn scan_workspace(root: &Path) -> std::io::Result<HygieneReport> {
    scan_workspace_with_hooks(root, false)
}

pub fn enforce_compile_time_hygiene(workspace_root: &Path) -> Result<(), String> {
    let report = scan_workspace_with_hooks(workspace_root, true)
        .map_err(|e| format!("failed scanning workspace {}: {e}", workspace_root.display()))?;
    if report.is_clean() {
        Ok(())
    } else {
        Err(report.format_compiler_diagnostics())
    }
}

pub fn scan_workspace_with_hooks(
    root: &Path,
    emit_cargo_rerun: bool,
) -> std::io::Result<HygieneReport> {
    let mut all_files = Vec::new();
    collect_repo_files(root, emit_cargo_rerun, &mut all_files)?;
    all_files.sort();

    let mut scanned_bytes = 0u64;
    let mut rust_files = 0usize;
    let mut violations = Vec::new();

    for file in &all_files {
        if emit_cargo_rerun {
            println!("cargo::rerun-if-changed={}", file.display());
        }

        if let Some(reason) = check_forbidden_path(file) {
            violations.push(HygieneViolation {
                path: file.clone(),
                line: 1,
                column: 1,
                kind: ViolationKind::ForbiddenPythonOrScriptFile,
                detail: reason,
            });
            continue;
        }

        let raw = fs::read(file)?;
        scanned_bytes = scanned_bytes.saturating_add(raw.len() as u64);

        if let Some(shebang_detail) = check_forbidden_shebang(&raw) {
            violations.push(HygieneViolation {
                path: file.clone(),
                line: 1,
                column: 1,
                kind: ViolationKind::ForbiddenInterpreterShebang,
                detail: shebang_detail,
            });
        }

        if file.extension().and_then(|e| e.to_str()) == Some("rs") {
            rust_files += 1;
            let content = String::from_utf8(raw).map_err(|e| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())
            })?;
            scan_rust_source(file, &content, &mut violations);
        }
    }

    Ok(HygieneReport {
        scanned_files: all_files.len(),
        rust_files,
        scanned_bytes,
        violations,
    })
}

fn collect_repo_files(
    dir: &Path,
    emit_cargo_rerun: bool,
    out: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    if dir.is_file() {
        out.push(dir.to_path_buf());
        return Ok(());
    }
    if emit_cargo_rerun {
        println!("cargo::rerun-if-changed={}", dir.display());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == "target"
            || name_str == ".oak"
            || name_str == ".git"
            || name_str == "__pycache__"
        {
            if name_str == "__pycache__" {
                out.push(path);
            }
            continue;
        }
        if path.is_dir() {
            collect_repo_files(&path, emit_cargo_rerun, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

pub fn check_forbidden_path(path: &Path) -> Option<String> {
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if file_name == "__pycache__" {
        return Some("Python __pycache__ directory is forbidden; repository must be 100% Rust".to_string());
    }
    for &bad_name in FORBIDDEN_FILENAMES {
        if file_name.eq_ignore_ascii_case(bad_name) {
            return Some(format!(
                "non-Rust manifest or script '{file_name}' is forbidden; repository must be 100% Rust"
            ));
        }
    }
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let lower = ext.to_ascii_lowercase();
        if FORBIDDEN_EXTENSIONS.contains(&lower.as_str()) {
            return Some(format!(
                "extension '.{ext}' is forbidden (no Python or non-Rust scripts allowed)"
            ));
        }
    }
    None
}

pub fn check_forbidden_shebang(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(b"#![") {
        return None;
    }
    if bytes.len() < 2 || bytes[0] != b'#' || bytes[1] != b'!' {
        return None;
    }
    let first_line_end = bytes
        .iter()
        .position(|&b| b == b'\n')
        .unwrap_or(bytes.len())
        .min(256);
    let line = String::from_utf8_lossy(&bytes[..first_line_end]).to_ascii_lowercase();
    for interp in ["python", "sh", "bash", "node", "deno", "bun", "ruby", "perl"] {
        if line.contains(interp) {
            return Some(format!(
                "interpreter shebang '{line}' is forbidden; all tooling must be compiled Rust"
            ));
        }
    }
    Some(format!("script shebang '{line}' is forbidden in pure-Rust repository"))
}

pub fn scan_rust_source(path: &Path, src: &str, violations: &mut Vec<HygieneViolation>) {
    let chars: Vec<char> = src.chars().collect();
    let len = chars.len();
    let mut idx = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;

    let advance = |ch: char, line: &mut usize, col: &mut usize| {
        if ch == '\n' {
            *line += 1;
            *col = 1;
        } else {
            *col += 1;
        }
    };

    while idx < len {
        let ch = chars[idx];

        if ch == '/' && idx + 1 < len && chars[idx + 1] == '/' {
            violations.push(HygieneViolation {
                path: path.to_path_buf(),
                line,
                column: col,
                kind: ViolationKind::LineComment,
                detail: "inline or doc line comments are forbidden".to_string(),
            });
            while idx < len && chars[idx] != '\n' {
                advance(chars[idx], &mut line, &mut col);
                idx += 1;
            }
            continue;
        }

        if ch == '/' && idx + 1 < len && chars[idx + 1] == '*' {
            violations.push(HygieneViolation {
                path: path.to_path_buf(),
                line,
                column: col,
                kind: ViolationKind::BlockComment,
                detail: "block comments are forbidden".to_string(),
            });
            advance(chars[idx], &mut line, &mut col);
            advance(chars[idx + 1], &mut line, &mut col);
            idx += 2;
            let mut depth = 1usize;
            while idx < len && depth > 0 {
                if idx + 1 < len && chars[idx] == '/' && chars[idx + 1] == '*' {
                    depth += 1;
                    advance(chars[idx], &mut line, &mut col);
                    advance(chars[idx + 1], &mut line, &mut col);
                    idx += 2;
                } else if idx + 1 < len && chars[idx] == '*' && chars[idx + 1] == '/' {
                    depth -= 1;
                    advance(chars[idx], &mut line, &mut col);
                    advance(chars[idx + 1], &mut line, &mut col);
                    idx += 2;
                } else {
                    advance(chars[idx], &mut line, &mut col);
                    idx += 1;
                }
            }
            continue;
        }

        if let Some((prefix_len, hashes)) = detect_raw_string(&chars, idx) {
            for offset in 0..prefix_len {
                advance(chars[idx + offset], &mut line, &mut col);
            }
            idx += prefix_len;
            while idx < len {
                if chars[idx] == '"' && has_closing_hashes(&chars, idx + 1, hashes) {
                    advance(chars[idx], &mut line, &mut col);
                    idx += 1;
                    for _ in 0..hashes {
                        advance(chars[idx], &mut line, &mut col);
                        idx += 1;
                    }
                    break;
                }
                advance(chars[idx], &mut line, &mut col);
                idx += 1;
            }
            continue;
        }

        if (ch == 'b' || ch == 'c') && idx + 1 < len && chars[idx + 1] == '"' {
            advance(chars[idx], &mut line, &mut col);
            advance(chars[idx + 1], &mut line, &mut col);
            idx += 2;
            consume_quoted_string(&chars, &mut idx, &mut line, &mut col, &advance);
            continue;
        }

        if ch == '"' {
            advance(chars[idx], &mut line, &mut col);
            idx += 1;
            consume_quoted_string(&chars, &mut idx, &mut line, &mut col, &advance);
            continue;
        }

        if ch == 'b' && idx + 1 < len && chars[idx + 1] == '\'' {
            advance(chars[idx], &mut line, &mut col);
            idx += 1;
            consume_char_or_lifetime(&chars, &mut idx, &mut line, &mut col, &advance);
            continue;
        }

        if ch == '\'' {
            consume_char_or_lifetime(&chars, &mut idx, &mut line, &mut col, &advance);
            continue;
        }

        if is_ident_start(ch) {
            let start_idx = idx;
            let start_line = line;
            let start_col = col;
            while idx < len && is_ident_continue(chars[idx]) {
                advance(chars[idx], &mut line, &mut col);
                idx += 1;
            }
            let prev_is_raw_ident =
                start_idx >= 2 && chars[start_idx - 2] == 'r' && chars[start_idx - 1] == '#';
            if !prev_is_raw_ident && idx - start_idx == 6 {
                let ident: String = chars[start_idx..idx].iter().collect();
                if ident == "unsafe" {
                    violations.push(HygieneViolation {
                        path: path.to_path_buf(),
                        line: start_line,
                        column: start_col,
                        kind: ViolationKind::UnsafeToken,
                        detail: "unsafe code is strictly forbidden".to_string(),
                    });
                }
            }
            continue;
        }

        advance(ch, &mut line, &mut col);
        idx += 1;
    }
}

fn consume_quoted_string<F>(
    chars: &[char],
    idx: &mut usize,
    line: &mut usize,
    col: &mut usize,
    advance: &F,
) where
    F: Fn(char, &mut usize, &mut usize),
{
    let len = chars.len();
    while *idx < len {
        let c = chars[*idx];
        advance(c, line, col);
        *idx += 1;
        if c == '\\' && *idx < len {
            advance(chars[*idx], line, col);
            *idx += 1;
            continue;
        }
        if c == '"' {
            break;
        }
    }
}

fn consume_char_or_lifetime<F>(
    chars: &[char],
    idx: &mut usize,
    line: &mut usize,
    col: &mut usize,
    advance: &F,
) where
    F: Fn(char, &mut usize, &mut usize),
{
    let len = chars.len();
    advance(chars[*idx], line, col);
    *idx += 1;
    if *idx >= len {
        return;
    }
    if chars[*idx] == '\\' {
        while *idx < len && chars[*idx] != '\n' {
            let c = chars[*idx];
            advance(c, line, col);
            *idx += 1;
            if c == '\\' && *idx < len {
                advance(chars[*idx], line, col);
                *idx += 1;
                continue;
            }
            if c == '\'' {
                break;
            }
        }
    } else if *idx + 1 < len
        && chars[*idx] != '\''
        && chars[*idx] != '\n'
        && chars[*idx + 1] == '\''
    {
        advance(chars[*idx], line, col);
        advance(chars[*idx + 1], line, col);
        *idx += 2;
    }
}

fn detect_raw_string(chars: &[char], idx: usize) -> Option<(usize, usize)> {
    let len = chars.len();
    let mut cursor = idx;
    if chars[cursor] == 'r' {
        cursor += 1;
    } else if (chars[cursor] == 'b' || chars[cursor] == 'c')
        && cursor + 1 < len
        && chars[cursor + 1] == 'r'
    {
        cursor += 2;
    } else {
        return None;
    }
    let mut hashes = 0usize;
    while cursor < len && chars[cursor] == '#' {
        hashes += 1;
        cursor += 1;
    }
    if cursor < len && chars[cursor] == '"' {
        Some((cursor - idx + 1, hashes))
    } else {
        None
    }
}

fn has_closing_hashes(chars: &[char], start: usize, hashes: usize) -> bool {
    if start + hashes > chars.len() {
        return false;
    }
    for i in 0..hashes {
        if chars[start + i] != '#' {
            return false;
        }
    }
    true
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_comments_unsafe_and_python_while_allowing_clean_rust() {
        let mut clean_violations = Vec::new();
        let valid_code = concat!(
            "pub fn parse<'a>(u: &'a str) -> (&'a str, char) {\n",
            "    let proto = \"https://oaktree.invalid/*not_comment*/\";\n",
            "    let raw = r#\"// still inside raw string /* ok */\"#;\n",
            "    (if u.is_empty() { proto } else { raw }, '/')\n",
            "}\n"
        );
        scan_rust_source(Path::new("valid.rs"), valid_code, &mut clean_violations);
        assert!(clean_violations.is_empty());

        let mut bad_line = Vec::new();
        let code_with_line = format!("pub fn f() {{}}\n{} forbidden\n", "/".repeat(2));
        scan_rust_source(Path::new("bad_line.rs"), &code_with_line, &mut bad_line);
        assert_eq!(bad_line.len(), 1);
        assert_eq!(bad_line[0].kind, ViolationKind::LineComment);

        let mut bad_block = Vec::new();
        let code_with_block = format!("pub fn g() {{ {}x{} }}\n", "/*", "*/");
        scan_rust_source(Path::new("bad_block.rs"), &code_with_block, &mut bad_block);
        assert_eq!(bad_block.len(), 1);
        assert_eq!(bad_block[0].kind, ViolationKind::BlockComment);

        assert!(check_forbidden_path(Path::new("scripts/helper.py")).is_some());
        assert!(check_forbidden_path(Path::new("pyproject.toml")).is_some());
        assert!(check_forbidden_path(Path::new("requirements.txt")).is_some());
        assert!(check_forbidden_path(Path::new("crates/oaktree-core/src/lib.rs")).is_none());

        let shebang = format!("#!/{}/env python3\nprint(1)\n", "usr/bin");
        assert!(check_forbidden_shebang(shebang.as_bytes()).is_some());
        assert!(check_forbidden_shebang(b"use std::path::Path;\n").is_none());
        assert!(check_forbidden_shebang(b"#![allow(dead_code)]\n").is_none());

        let tmp = std::env::temp_dir().join(format!(
            "oaktree_hygiene_neg_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("src")).expect("mkdir");
        fs::write(tmp.join("src/clean.rs"), "pub fn ok() -> u32 { 1 }\n").expect("write clean");
        assert!(scan_workspace(&tmp).expect("scan clean").is_clean());

        let py_file = tmp.join("tool.py");
        fs::write(&py_file, "x = 1\n").expect("write py");
        let rep_py = scan_workspace(&tmp).expect("scan py");
        assert!(!rep_py.is_clean());
        assert_eq!(rep_py.violations[0].kind, ViolationKind::ForbiddenPythonOrScriptFile);
        let _ = fs::remove_file(&py_file);

        let comment_rs = tmp.join("src/bad.rs");
        fs::write(&comment_rs, format!("pub fn bad() {{}}\n{} no\n", "/".repeat(2))).expect("write bad");
        let rep_c = scan_workspace(&tmp).expect("scan comment");
        assert!(!rep_c.is_clean());
        assert_eq!(rep_c.violations[0].kind, ViolationKind::LineComment);
        let _ = fs::remove_dir_all(&tmp);
    }
}
