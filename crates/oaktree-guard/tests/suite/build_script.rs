use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

use crate::folder::Folder;

const WORKSPACE: &str = include_str!("../../../../Cargo.toml");

fn repository() -> Folder {
    let folder = Folder::new();
    let guard = env!("CARGO_MANIFEST_DIR");
    let lints = &WORKSPACE[WORKSPACE.find("[workspace.lints.rust]").expect("the lints are set")..];
    folder.write("Cargo.toml", format!("[workspace]\nresolver = \"3\"\nmembers = [\"crates/a\"]\n\n{lints}"));
    folder.write(
        "crates/a/Cargo.toml",
        format!(
            "[package]\nname = \"a\"\nedition = \"2024\"\n\n[lints]\nworkspace = true\n\n\
             [build-dependencies]\noaktree-guard = {{ path = '{guard}' }}\n"
        ),
    );
    folder.write("crates/a/build.rs", "fn main() { oaktree_guard::enforce(); }\n");
    folder.write("crates/a/src/lib.rs", "pub fn a() {}\n");
    folder.write("docs/a.svg", "<svg/>\n");
    folder.write(".git/HEAD", "");
    folder
}

fn build(folder: &Path, target: &str) -> (bool, String) {
    thread::sleep(Duration::from_millis(20));
    let output = Command::new(env!("CARGO"))
        .args(["build", "--offline", "--verbose"])
        .current_dir(folder)
        .env("CARGO_TARGET_DIR", folder.join(target))
        .output()
        .expect("cargo runs");
    (output.status.success(), String::from_utf8_lossy(&output.stderr).into_owned())
}

#[test]
fn a_build_stops_at_a_violation_anywhere_in_the_repository() {
    let folder = repository();
    let (passed, text) = build(folder.path(), "target");
    assert!(passed, "{text}");

    folder.write("docs/a.svg", "<svg>\n<!-- a --></svg>\n");
    folder.write("crates/a/src/lib.rs", "pub fn a() {}\n// b\n");
    let (passed, text) = build(folder.path(), "target");
    assert!(!passed, "{text}");
    assert!(text.contains("  crates/a/src/lib.rs:2: comments are refused\n"), "{text}");
    assert!(text.contains("  docs/a.svg:2: comments are refused\n"), "{text}");
}

#[test]
fn the_check_runs_again_after_an_edit_and_only_then() {
    let folder = repository();
    for target in ["target", "built"] {
        let ran = |text: &str| text.contains("/build_script_build`");
        let (passed, text) = build(folder.path(), target);
        assert!(passed && ran(&text), "{text}");
        let (passed, text) = build(folder.path(), target);
        assert!(passed && !ran(&text), "{text}");
        for name in ["docs/a.svg", "docs/new.md", "crates/a/tests/new.txt"] {
            folder.write(name, "<svg/>\n");
            let (passed, text) = build(folder.path(), target);
            assert!(passed && ran(&text), "{name}\n{text}");
            let (passed, text) = build(folder.path(), target);
            assert!(passed && !ran(&text), "{name}\n{text}");
        }
    }
}
