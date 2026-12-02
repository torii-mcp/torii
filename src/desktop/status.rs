//! `torii desktop status`: which desktops are found and set up.

use super::{data_home, Desktop};
use crate::console::Table;
use crate::error::Result;

pub(super) fn run() -> Result<()> {
    let data = data_home()?;
    let mut table = Table::new(&["DESKTOP", "ON THIS MACHINE", "HELPER", "ENABLED"]);
    table.tone_column(1).tone_column(2).tone_column(3);
    for desktop in Desktop::ALL {
        let helper = match (desktop.installed(&data), desktop.current(&data)) {
            (false, _) => "not installed",
            (true, true) => "installed",
            (true, false) => "stale, run install",
        };
        let enabled = match desktop.enabled() {
            Some(true) => "yes",
            Some(false) => "no",
            None => "-",
        };
        table.row([
            desktop.name(),
            if desktop.found() {
                "found"
            } else {
                "not found"
            },
            helper,
            enabled,
        ]);
    }
    table.print();
    Ok(())
}
