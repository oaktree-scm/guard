use std::ffi::OsStr;
use std::fs::{self, DirEntry, File};
use std::io::{self, Read};
use std::path::Path;

use crate::text::Lines;
use crate::toml::{Document, Value};
use crate::{Report, Rule, Violation, lints, markup, names, rust, toml, yaml};

const SETTINGS: &str = "guard.toml";

pub(crate) fn check(root: &Path, build_folder: Option<&Path>) -> io::Result<Report> {
    let mut walk = Walk {
        root,
        build_folder,
        holds_ai: false,
        report: Report::default(),
    };
    walk.read_settings()?;
    walk.folder(root)?;
    walk.report
        .violations
        .sort_by(|left, right| (&left.path, left.line).cmp(&(&right.path, right.line)));
    Ok(walk.report)
}

struct Walk<'a> {
    root: &'a Path,
    build_folder: Option<&'a Path>,
    holds_ai: bool,
    report: Report,
}

impl Walk<'_> {
    fn read_settings(&mut self) -> io::Result<()> {
        let path = self.root.join(SETTINGS);
        let Some(raw) = unless_gone(fs::read(&path))? else {
            return Ok(());
        };
        let source = String::from_utf8_lossy(&raw);
        let mut lines = Lines::of(&source);
        for entry in Document::read(&source).entries {
            match (entry.path.join(".").as_str(), &entry.value) {
                ("holds_ai", Value::Word(word)) if word == "true" => self.holds_ai = true,
                ("holds_ai", Value::Word(word)) if word == "false" => {}
                (name, _) => {
                    let message = format!("{name} is not understood; the only setting is holds_ai = true or false");
                    self.refuse(&path, lines.line(entry.at), Rule::Settings, message);
                }
            }
        }
        Ok(())
    }

    fn refuse(&mut self, path: &Path, line: usize, rule: Rule, message: String) {
        self.report.violations.push(Violation {
            path: path.strip_prefix(self.root).unwrap_or(path).to_path_buf(),
            line,
            rule,
            message,
        });
    }

    fn folder(&mut self, folder: &Path) -> io::Result<bool> {
        let Some(listing) = unless_gone(fs::read_dir(folder))? else {
            return Ok(true);
        };
        let mut entries = listing.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(DirEntry::file_name);
        let is_root = folder == self.root;
        if !is_root && holds(&entries, ".git") {
            return Ok(false);
        }
        let watched_before = self.report.watched.len();
        let mut is_whole = !is_root;
        for entry in &entries {
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() && self.is_left_out(entry, &entries) {
                is_whole = false;
                continue;
            }
            if is_root && entry.file_name() == ".git" {
                continue;
            }
            if self.is_name_refused(&path) {
                continue;
            }
            if kind.is_dir() {
                is_whole &= self.folder(&path)?;
            } else if kind.is_file() {
                self.report.files += 1;
                self.file(&path)?;
                self.report.watched.push(path);
            }
        }
        if is_whole {
            self.report.watched.truncate(watched_before);
            self.report.watched.push(folder.to_path_buf());
        }
        Ok(is_whole)
    }

    fn is_left_out(&self, entry: &DirEntry, beside: &[DirEntry]) -> bool {
        let name = entry.file_name();
        let path = entry.path();
        name == ".git"
            || name == ".oak"
            || self.build_folder == Some(path.as_path())
            || (name == "target"
                && (holds(beside, "Cargo.toml") || path.join("CACHEDIR.TAG").is_file()))
    }

    fn is_name_refused(&mut self, path: &Path) -> bool {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Some(message) = names::script(&name) {
            self.refuse(path, 1, Rule::ScriptFile, message);
            return true;
        }
        if !self.holds_ai && names::ai(path) {
            let message = format!("{name} instructs AI tools and belongs in the workshop repository");
            self.refuse(path, 1, Rule::AiFile, message);
            return true;
        }
        false
    }

    fn file(&mut self, path: &Path) -> io::Result<()> {
        let name = path.file_name().unwrap_or_default();
        let extension = path
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let is_lock = name == "Cargo.lock";
        let is_read_whole = is_lock
            || matches!(
                extension.as_str(),
                "rs" | "toml" | "yml" | "yaml" | "svg" | "html" | "htm" | "xhtml" | "xml"
            );
        let Some(raw) = unless_gone(read(path, is_read_whole))? else {
            return Ok(());
        };
        if let Some(message) = names::shebang(&raw) {
            self.refuse(path, 1, Rule::Shebang, message);
        }
        if !is_read_whole {
            return Ok(());
        }
        let source = match String::from_utf8(raw) {
            Ok(source) => source,
            Err(broken) => String::from_utf8_lossy(broken.as_bytes()).into_owned(),
        };
        let source = source.strip_prefix('\u{feff}').unwrap_or(&source);
        let mut lines = Lines::of(source);
        let (rule, comments) = match extension.as_str() {
            _ if is_lock => (Rule::TomlComment, toml::lock_comments(source)),
            "rs" => {
                for (rule, at) in rust::scan(source) {
                    let message = match rule {
                        Rule::UnsafeCode => "unsafe code is refused",
                        _ => "comments are refused",
                    };
                    self.refuse(path, lines.line(at), rule, message.to_string());
                }
                return Ok(());
            }
            "toml" => (Rule::TomlComment, toml::comments(source)),
            "yml" | "yaml" => (Rule::YamlComment, yaml::comments(source)),
            _ => (Rule::MarkupComment, markup::comments(source)),
        };
        for at in comments {
            let line = lines.line(at);
            self.refuse(path, line, rule, "comments are refused".to_string());
        }
        if name == "Cargo.toml" {
            for (rule, at, message) in lints::scan(source) {
                self.refuse(path, lines.line(at), rule, message);
            }
        }
        Ok(())
    }
}

fn holds(entries: &[DirEntry], name: &str) -> bool {
    entries.iter().any(|entry| entry.file_name() == name)
}

fn read(path: &Path, whole: bool) -> io::Result<Vec<u8>> {
    if whole {
        return fs::read(path);
    }
    let mut start = Vec::new();
    File::open(path)?.take(256).read_to_end(&mut start)?;
    Ok(start)
}

fn unless_gone<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
