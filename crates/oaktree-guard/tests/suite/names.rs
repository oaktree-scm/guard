use std::path::Path;

use oaktree_guard::Rule;

use crate::folder::Folder;

fn rules(name: &str, text: &str) -> Vec<Rule> {
    Folder::with(&[(name, text)])
        .violations()
        .into_iter()
        .map(|violation| violation.rule)
        .collect()
}

#[test]
fn script_files_are_refused() {
    for name in [
        "a.py", "a.pyi", "a.ipynb", "deep/er/a.sh", "a.SH", "a.bash", "a.zsh", "a.js", "a.mjs", "a.cjs",
        "a.jsx", "a.ts", "a.tsx", "a.d.ts", "a.rb", "a.pl", "a.pm", "pyproject.toml", "requirements.txt",
        "Pipfile", "setup.cfg", "tox.ini", ".python-version", "package.json", "__pycache__/a.bin",
    ] {
        assert_eq!(rules(name, ""), [Rule::ScriptFile], "{name}");
    }
}

#[test]
fn names_near_a_script_pass() {
    for name in ["a.rs", "sh", "py", "a.json", "a.shx", "a.sh.md", "js/a.txt", "requirements.md", "a.lock"] {
        assert_eq!(rules(name, ""), [], "{name}");
    }
}

#[test]
fn a_script_without_an_extension_is_refused() {
    for text in ["#!/bin/sh\n", "#!/usr/bin/env python3\nx", "#!/usr/bin/env -S cargo\n", "#!"] {
        assert_eq!(rules("tool", text), [Rule::Shebang], "{text}");
    }
    assert_eq!(rules("src/a.rs", "#!/usr/bin/env cargo\n"), [Rule::Shebang]);
}

#[test]
fn what_only_looks_like_a_shebang_passes() {
    for text in ["", "#", "# !/bin/sh", " #!/bin/sh", "a\n#!/bin/sh\n"] {
        assert_eq!(rules("tool", text), [], "{text}");
    }
    assert_eq!(rules("src/a.rs", "#![allow(dead_code)]\n"), []);
}

const AI_FILES: &[&str] = &[
    "CLAUDE.md",
    "crates/a/CLAUDE.md",
    "AGENTS.md",
    "GEMINI.md",
    ".claude/settings.json",
    "crates/a/.claude/settings.json",
    ".cursor/rules/a.mdc",
    ".cursorrules",
    ".github/copilot-instructions.md",
    ".mcp.json",
];

#[test]
fn ai_instruction_files_are_refused() {
    for name in AI_FILES {
        assert_eq!(rules(name, "x"), [Rule::AiFile], "{name}");
    }
}

#[test]
fn names_near_an_ai_instruction_file_pass() {
    for name in ["guide/agents.md", "claude.rs", "copilot-instructions.md", "docs/cursor/a.md", "mcp.json"] {
        assert_eq!(rules(name, "x"), [], "{name}");
    }
}

#[test]
fn a_repository_that_holds_ai_files_says_so_and_keeps_the_other_rules() {
    let folder = Folder::with(&[("guard.toml", "holds_ai = true\n")]);
    for name in AI_FILES {
        folder.write(name, "x");
    }
    assert_eq!(folder.violations(), []);

    folder.write(".claude/hook.sh", "x");
    folder.write(".claude/a.toml", "# a\n");
    let found: Vec<Rule> = folder.violations().into_iter().map(|violation| violation.rule).collect();
    assert_eq!(found, [Rule::TomlComment, Rule::ScriptFile]);
}

#[test]
fn only_a_true_setting_in_the_top_folder_counts() {
    let folder = Folder::with(&[("guard.toml", "holds_ai = false\n"), ("CLAUDE.md", "x")]);
    assert_eq!(folder.violations().len(), 1);

    let folder = Folder::with(&[("a/guard.toml", "holds_ai = true\n"), ("a/CLAUDE.md", "x")]);
    assert_eq!(folder.violations().len(), 1);
}

#[test]
fn a_setting_that_is_not_understood_is_refused() {
    for text in ["hold_ai = true\n", "holds_ai = \"true\"\n", "holds_ai = 1\n", "[a]\nholds_ai = true\n"] {
        assert_eq!(rules("guard.toml", text), [Rule::Settings], "{text}");
    }
    let folder = Folder::with(&[("guard.toml", "holds_ai = false\nother = 1\n")]);
    let found = folder.violations();
    assert_eq!((found[0].path.as_path(), found[0].line), (Path::new("guard.toml"), 2));
}
