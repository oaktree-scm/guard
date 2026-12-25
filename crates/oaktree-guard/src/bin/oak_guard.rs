use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    let path = match arguments.as_slice() {
        [command] if command == "check" => Path::new("."),
        [command, path] if command == "check" && !path.to_string_lossy().starts_with('-') => Path::new(path),
        _ => {
            eprintln!("usage: oak-guard check [path]");
            return ExitCode::from(2);
        }
    };
    match check(path) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("oak-guard could not check {}: {error}", path.display());
            ExitCode::from(2)
        }
    }
}

fn check(path: &Path) -> io::Result<bool> {
    let root = oaktree_guard::find_root(path)?;
    let report = oaktree_guard::check(&root)?;
    let mut out = io::stdout().lock();
    for violation in &report.violations {
        writeln!(out, "{violation}")?;
    }
    eprintln!(
        "{}: {} files checked, {} violations",
        root.display(),
        report.files,
        report.violations.len()
    );
    Ok(report.violations.is_empty())
}
