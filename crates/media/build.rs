//! Builds the Swift export helper with the system `swiftc`, so the helper
//! ships inside every `MyCut` binary that needs it. Every `.swift` file in
//! `helper/` goes in, sorted so builds are reproducible.

use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    println!("cargo:rerun-if-changed=helper");
    let Some(out) = std::env::var_os("OUT_DIR").map(PathBuf::from) else {
        eprintln!("OUT_DIR is not set");
        return ExitCode::FAILURE;
    };
    let entries = match std::fs::read_dir("helper") {
        Ok(entries) => entries,
        Err(err) => {
            eprintln!("couldn't read the helper folder: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mut sources: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "swift"))
        .collect();
    sources.sort();
    if sources.is_empty() {
        eprintln!("no Swift files in helper/");
        return ExitCode::FAILURE;
    }
    let status = Command::new("swiftc")
        .args(["-O", "-swift-version", "5", "-suppress-warnings"])
        .args(&sources)
        .arg("-o")
        .arg(out.join("mycut-av"))
        .status();
    match status {
        Ok(s) if s.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(err) => {
            eprintln!("couldn't run swiftc (install Xcode or its command line tools): {err}");
            ExitCode::FAILURE
        }
    }
}
