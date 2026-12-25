use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};

use oaktree_guard::{Rule, Violation};

static NEXT: AtomicUsize = AtomicUsize::new(0);

pub struct Folder {
    path: PathBuf,
}

impl Folder {
    pub fn new() -> Folder {
        let name = format!("oaktree-guard-{}-{}", process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).expect("the test folder is made");
        Folder {
            path: fs::canonicalize(path).expect("the test folder exists"),
        }
    }

    pub fn with(files: &[(&str, &str)]) -> Folder {
        let folder = Folder::new();
        for (name, text) in files {
            folder.write(name, text);
        }
        folder
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        let path = self.path.join(name);
        fs::create_dir_all(path.parent().expect("a file has a folder")).expect("the folder is made");
        fs::write(path, text).expect("the file is written");
    }

    pub fn violations(&self) -> Vec<Violation> {
        oaktree_guard::check(&self.path).expect("the folder is read").violations
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn lines(name: &str, text: &str, rule: Rule) -> Vec<usize> {
    let folder = Folder::with(&[(name, text)]);
    folder
        .violations()
        .into_iter()
        .map(|violation| {
            assert_eq!(violation.rule, rule, "{violation}\n{text}");
            assert_eq!(violation.path, Path::new(name));
            violation.line
        })
        .collect()
}

pub fn assert_lines(name: &str, rule: Rule, cases: &[(&str, &[usize])]) {
    for (text, expected) in cases {
        assert_eq!(lines(name, text, rule), *expected, "in {name}:\n{text}");
    }
}
