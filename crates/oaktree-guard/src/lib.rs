mod lints;
mod markup;
mod names;
mod rust;
mod text;
mod toml;
mod walk;
mod yaml;

use std::env;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rule {
    RustComment,
    UnsafeCode,
    TomlComment,
    YamlComment,
    MarkupComment,
    ScriptFile,
    Shebang,
    AiFile,
    CrateLints,
    WorkspaceLints,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub path: PathBuf,
    pub line: usize,
    pub rule: Rule,
    pub message: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.path.display(), self.line, self.message)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Report {
    pub files: usize,
    pub violations: Vec<Violation>,
    pub watched: Vec<PathBuf>,
}

#[track_caller]
pub fn enforce() {
    let start = env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .expect("oaktree_guard::enforce() is meant to be called from a build script");
    let build_folder = env::var_os("OUT_DIR").map(PathBuf::from).and_then(|out| {
        out.ancestors()
            .find(|folder| folder.join("CACHEDIR.TAG").is_file())
            .and_then(|folder| fs::canonicalize(folder).ok())
    });
    let checked = find_root(&start)
        .and_then(|root| Ok((walk::check(&root, build_folder.as_deref())?, root)));
    let (report, root) = match checked {
        Ok(checked) => checked,
        Err(error) => panic!("oaktree-guard could not read {}: {error}", start.display()),
    };
    let mut lines = String::new();
    for path in &report.watched {
        lines.push_str("cargo::rerun-if-changed=");
        lines.push_str(&path.to_string_lossy());
        lines.push('\n');
    }
    print!("{lines}");
    if !report.violations.is_empty() {
        let mut message = format!(
            "oaktree-guard refuses {} (violations: {})\n",
            root.display(),
            report.violations.len()
        );
        for violation in &report.violations {
            message.push_str(&format!("  {violation}\n"));
        }
        panic!("{message}");
    }
}

pub fn check(root: &Path) -> io::Result<Report> {
    walk::check(root, None)
}

pub fn find_root(start: &Path) -> io::Result<PathBuf> {
    let start = fs::canonicalize(start)?;
    let mut locked = None;
    for folder in start.ancestors() {
        if folder.join(".git").exists() || folder.join(".cargo-ok").exists() {
            return Ok(folder.to_path_buf());
        }
        if folder.join("Cargo.lock").is_file() {
            locked = Some(folder);
        }
    }
    Ok(locked.unwrap_or(&start).to_path_buf())
}
