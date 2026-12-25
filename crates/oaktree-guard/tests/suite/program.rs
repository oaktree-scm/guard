use std::path::Path;
use std::process::{Command, Output};

use crate::folder::Folder;

fn oak_guard(folder: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oak-guard"))
        .args(arguments)
        .current_dir(folder)
        .output()
        .expect("oak-guard runs")
}

#[test]
fn violations_are_printed_with_their_file_and_line() {
    let folder = Folder::with(&[
        (".git/HEAD", ""),
        ("src/lib.rs", "fn f() {}\n\n// a\n"),
        ("a.toml", "b = 1 # a\n"),
        ("run.sh", ""),
    ]);
    for (start, arguments) in [("", ["check"].as_slice()), ("src", &["check"]), ("", &["check", "src"])] {
        let output = oak_guard(&folder.path().join(start), arguments);
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "a.toml:1: comments are refused\n\
             run.sh:1: .sh files are refused; everything here is Rust\n\
             src/lib.rs:3: comments are refused\n"
        );
    }
}

#[test]
fn a_clean_repository_prints_no_violations() {
    let folder = Folder::with(&[(".git/HEAD", ""), ("src/lib.rs", "fn f() {}\n")]);
    let output = oak_guard(folder.path(), &["check"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"");
}

#[test]
fn a_wrong_call_is_not_taken_for_a_clean_repository() {
    let folder = Folder::new();
    for arguments in [[].as_slice(), &["chekc"], &["check", "--all"], &["check", "a", "b"], &["check", "gone"]] {
        assert_eq!(oak_guard(folder.path(), arguments).status.code(), Some(2), "{arguments:?}");
    }
}

#[test]
fn this_repository_passes_its_own_check() {
    let output = oak_guard(Path::new(env!("CARGO_MANIFEST_DIR")), &["check"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn a_large_file_full_of_comments_is_reported_quickly() {
    let folder = Folder::with(&[("src/lib.rs", &"// a\n".repeat(100_000))]);
    let start = std::time::Instant::now();
    let found = folder.violations();
    assert_eq!((found.len(), found[99_999].line), (100_000, 100_000));
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
}
