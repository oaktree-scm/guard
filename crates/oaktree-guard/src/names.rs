use std::path::Path;

const SCRIPT_EXTENSIONS: &[&str] = &[
    "py", "pyi", "pyw", "pyx", "pxd", "pyc", "pyo", "ipynb", "sh", "bash", "zsh", "ksh", "fish",
    "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "rb", "pl", "pm",
];

const SCRIPT_NAMES: &[&str] = &[
    "__pycache__",
    "pyproject.toml",
    "requirements.txt",
    "requirements-dev.txt",
    "pipfile",
    "pipfile.lock",
    "poetry.lock",
    "uv.lock",
    "setup.py",
    "setup.cfg",
    "tox.ini",
    ".python-version",
    "package.json",
];

const AI_NAMES: &[&str] = &[
    "CLAUDE.md",
    "AGENTS.md",
    "GEMINI.md",
    ".claude",
    ".cursor",
    ".cursorrules",
    ".mcp.json",
];

pub(crate) fn script(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    if SCRIPT_NAMES.contains(&lower.as_str()) {
        return Some(format!("{name} belongs to Python or JavaScript; everything here is Rust"));
    }
    let extension = Path::new(&lower).extension()?.to_str()?;
    SCRIPT_EXTENSIONS
        .contains(&extension)
        .then(|| format!(".{extension} files are refused; everything here is Rust"))
}

pub(crate) fn shebang(start: &[u8]) -> Option<String> {
    if !start.starts_with(b"#!") || start.starts_with(b"#![") {
        return None;
    }
    let line = start.split(|byte| *byte == b'\n').next().unwrap_or(start);
    Some(format!(
        "a script that starts with {} is refused; tools are programs written in Rust",
        String::from_utf8_lossy(line).trim_end()
    ))
}

pub(crate) fn ai(path: &Path) -> bool {
    let named = |part: Option<&Path>, wanted: &str| {
        part.and_then(Path::file_name).is_some_and(|name| name == wanted)
    };
    AI_NAMES.iter().any(|name| named(Some(path), name))
        || (named(Some(path), "copilot-instructions.md") && named(path.parent(), ".github"))
}
