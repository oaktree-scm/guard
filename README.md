<img src="https://raw.githubusercontent.com/oaktree-scm/.github/main/headers/guard.svg">

# guard

The source rules that every Oak repository is built and checked with. A build stops when a file
breaks one of them, and so does CI.

## What it refuses

- Comments in Rust, doc comments included, and in TOML, YAML, SVG, HTML and XML. In a YAML block such
  as `run: |`, a line that starts with `#` counts as a comment too. The two lines Cargo writes at the
  top of `Cargo.lock` are allowed.
- `unsafe` in Rust.
- Python, shell, JavaScript, TypeScript, Ruby and Perl files, and any file that starts with `#!`.
- Instruction files for AI tools: `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, `.claude`, `.cursor`,
  `.cursorrules`, `.mcp.json` and `.github/copilot-instructions.md`.
- A crate without `[lints] workspace = true`, and a workspace whose lints are weaker than the ones in
  this repository's `Cargo.toml`: `unsafe_code` forbidden, and clippy's `all`, `unwrap_used`,
  `dbg_macro`, `todo` and `unimplemented` denied.

It leaves out `.git`, `.oak`, Cargo's build folder, and repositories checked out inside this one.

## Use it in a repository

Add it to one crate, the highest in the repository, because every edit builds that crate again:

```toml
[build-dependencies]
oaktree-guard = { git = "https://github.com/oaktree-scm/guard", tag = "v0.1.0" }
```

and call it from that crate's `build.rs`:

```rust
fn main() {
    oaktree_guard::enforce();
}
```

It checks the whole repository, whichever crate calls it, and runs again when a file changes. After
that, every crate that calls it is built again too. A new file directly in the top folder is noticed
at the next run, or by CI.

Then let CI do the same, with clippy and the tests:

```yaml
name: ci
on:
  push:
    branches: [main]
  pull_request:
permissions:
  contents: read
jobs:
  check:
    uses: oaktree-scm/guard/.github/workflows/check.yml@main
    with:
      packages: fuse3
      tests: not test(slow)
```

Both inputs may be left out. `packages` names extra apt packages, and `tests` is a nextest filter
expression.

## Check by hand

```sh
cargo run --bin oak-guard -- check ../some-repository
```

It prints each violation as `file:line: message` and exits with 1 if there are any.

## Settings

A repository that is meant to hold instruction files for AI tools says so in a `guard.toml` in its
top folder. There are no other settings.

```toml
holds_ai = true
```
