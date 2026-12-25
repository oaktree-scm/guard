use std::path::Path;

use oaktree_guard::Rule;

use crate::folder::{Folder, assert_lines};

const WORKSPACE: &str = include_str!("../../../../Cargo.toml");

#[test]
fn a_crate_that_uses_the_workspace_lints_passes() {
    assert_lines(
        "crates/a/Cargo.toml",
        Rule::CrateLints,
        &[
            ("[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n", &[]),
            ("[package]\nname = \"a\"\n[lints]\n\"workspace\"=true\n", &[]),
            ("lints.workspace = true\n[package]\nname = \"a\"\n", &[]),
            ("lints = { workspace = true }\npackage = { name = \"a\" }\n", &[]),
        ],
    );
}

#[test]
fn a_crate_that_does_not_use_the_workspace_lints_is_refused() {
    assert_lines(
        "crates/a/Cargo.toml",
        Rule::CrateLints,
        &[
            ("[package]\nname = \"a\"\n", &[1]),
            ("\n[package]\nname = \"a\"\n[lints]\nworkspace = false\n", &[2]),
            ("[package]\nname = \"a\"\n[lints.rust]\nunsafe_code = \"forbid\"\n", &[1]),
            ("[package]\nname = \"a\"\ndescription = \"\"\"\n[lints]\nworkspace = true\n\"\"\"\n", &[1]),
            ("[package]\nname = \"a\"\n[package.metadata.lints]\nworkspace = true\n", &[1]),
            ("package.name = \"a\"\n", &[1]),
        ],
    );
}

#[test]
fn every_lint_of_the_workspace_is_needed() {
    let weaker = [
        ("unsafe_code = \"forbid\"", "unsafe_code = \"deny\""),
        ("\nall = { level = \"deny\"", "\nall = { level = \"warn\""),
        ("unwrap_used = \"deny\"", "unwrap_used = \"warn\""),
        ("dbg_macro = \"deny\"", "dbg_macro = \"allow\""),
        ("todo = \"deny\"", "todo = \"warn\""),
        ("unimplemented = \"deny\"", "unimplemented = \"warn\""),
    ];
    assert_eq!(Folder::with(&[("Cargo.toml", WORKSPACE)]).violations(), []);
    for (strong, weak) in weaker {
        assert_eq!(WORKSPACE.matches(strong).count(), 1, "{strong}");
        let line = 1 + WORKSPACE[..WORKSPACE.find(strong).expect("the lint is set")].matches('\n').count()
            + usize::from(strong.starts_with('\n'));
        assert_lines("Cargo.toml", Rule::WorkspaceLints, &[(&WORKSPACE.replace(strong, weak), &[line])]);
        let gone: String = WORKSPACE
            .lines()
            .filter(|text| !text.starts_with(strong.trim_start()))
            .flat_map(|text| [text, "\n"])
            .collect();
        assert_lines("Cargo.toml", Rule::WorkspaceLints, &[(&gone, &[1])]);
    }
}

#[test]
fn the_lints_may_be_written_in_other_ways_and_be_stricter() {
    let same = "[workspace]\nmembers = [\"a\", 'b']\n\n[workspace.lints]\nrust.unsafe_code = \"forbid\"\n\
        clippy = { all = { priority = -1, level = \"forbid\" }, unwrap_used = \"forbid\", dbg_macro = 'deny' }\n\
        [workspace.lints.clippy.todo]\nlevel = \"deny\"\n[workspace.lints.\"clippy\"]\nunimplemented = \"deny\"\n";
    assert_lines("Cargo.toml", Rule::WorkspaceLints, &[(same, &[])]);
}

#[test]
fn a_workspace_without_lints_and_a_crate_in_one_file_are_both_checked() {
    let folder = Folder::with(&[("Cargo.toml", "[package]\nname = \"a\"\n\n[workspace]\n")]);
    let found = folder.violations();
    assert_eq!(found.iter().filter(|violation| violation.rule == Rule::CrateLints).count(), 1);
    assert_eq!(found.iter().filter(|violation| violation.rule == Rule::WorkspaceLints).count(), 6);
    assert!(found.iter().all(|violation| violation.path == Path::new("Cargo.toml")));
}
