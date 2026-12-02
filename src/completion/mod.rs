//! `torii autocomplete`: Tab completion for bash, zsh, fish and PowerShell.
//!
//! The script each shell loads only passes the command line back to Torii:
//! `torii __complete --cur=<word> <words before it>`, and prints one candidate
//! per line (`candidates`). So the commands come from the same list as the
//! help, values come from the configuration as it is now, and an installed
//! script never needs updating. `shells` knows where each shell looks;
//! `install` is the checklist and `status` the table.

mod candidates;
mod install;
mod shells;
mod status;

use crate::error::{Error, Result};

/// Route `torii autocomplete <args>`.
pub fn run(args: &[String]) -> Result<()> {
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    match words.as_slice() {
        ["install"] => install::run(false),
        ["install", "--detected"] => install::run(true),
        ["status" | "check"] => status::run(),
        _ => Err(Error::Usage(
            crate::help::nearest(&[&["autocomplete"], words.as_slice()].concat()).into(),
        )),
    }
}

/// `torii __complete --cur=<word> <words before it>`: the shells' callback.
/// Prints the candidates, one per line, and never fails: a broken
/// configuration only means fewer candidates.
pub fn complete(args: &[String]) {
    let (current, before) = match args.split_first() {
        Some((first, rest)) if first.starts_with("--cur=") => (&first["--cur=".len()..], rest),
        _ => ("", args),
    };
    let before = before.iter().map(String::as_str).collect::<Vec<_>>();
    let context = candidates::Context::load();
    for candidate in candidates::candidates(&context, &before, current) {
        println!("{candidate}");
    }
}
