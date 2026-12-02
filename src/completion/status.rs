//! `torii autocomplete status`: which shells are found and set up.

use super::shells::Shell;
use crate::console::Table;
use crate::error::Result;

pub(super) fn run() -> Result<()> {
    let mut table = Table::new(&["SHELL", "ON THIS MACHINE", "COMPLETION"]);
    table.tone_column(1).tone_column(2);
    for shell in Shell::here() {
        let found = shell.found();
        let completion = match shell.setup() {
            Some(setup) if setup.installed() && setup.current() => "installed",
            Some(setup) if setup.installed() => "incomplete, run install",
            Some(_) => "not installed",
            None => "-",
        };
        table.row([
            shell.name(),
            if found { "found" } else { "not found" },
            completion,
        ]);
    }
    table.print();
    Ok(())
}
