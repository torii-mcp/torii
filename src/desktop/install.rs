//! `torii desktop install`: a checklist of the desktops on this machine.
//!
//! A desktop already set up comes ticked. Applying installs or updates every
//! ticked one and removes every unticked one that was set up. `--detected`
//! skips the questions and sets up every desktop found, removing nothing: it
//! is what the installer runs when there is no terminal to ask in.

use std::io::IsTerminal as _;
use std::path::Path;

use super::{data_home, entry, Desktop, Outcome};
use crate::error::{Error, Result};

pub(super) fn run(detected_only: bool) -> Result<()> {
    let data = data_home()?;
    entry::write(&data)?;
    let offered = Desktop::ALL
        .into_iter()
        .filter(|desktop| desktop.found() || desktop.installed(&data))
        .collect::<Vec<_>>();

    let ask = !detected_only;
    if ask && (!std::io::stdin().is_terminal() || !std::io::stderr().is_terminal()) {
        return Err(Error::Usage(
            "`torii desktop install` asks in a terminal; without one, run `torii desktop install --detected` to set up every desktop found".into(),
        ));
    }
    let _ = cliclack::intro("Torii · desktop integration");
    for desktop in Desktop::ALL {
        if !offered.contains(&desktop) {
            let _ = cliclack::log::remark(format!("{}: not found on this machine", desktop.name()));
        }
    }
    if offered.is_empty() {
        let _ = cliclack::outro(
            "Nothing to set up: neither GNOME nor KDE Plasma is here. Other desktops are in the book, under \"Linux desktops\".",
        );
        return Ok(());
    }

    let wanted = if ask {
        match choose(&offered, &data)? {
            Some(wanted) => wanted,
            None => {
                let _ = cliclack::outro_cancel("Nothing changed.");
                return Ok(());
            }
        }
    } else {
        offered
            .iter()
            .copied()
            .filter(|desktop| desktop.found())
            .collect()
    };

    for desktop in offered {
        let outcome = if wanted.contains(&desktop) {
            desktop.install(&data)
        } else if desktop.installed(&data) && ask {
            desktop.uninstall(&data)
        } else {
            continue;
        };
        report(desktop, outcome);
    }
    let _ = cliclack::outro("Done.");
    Ok(())
}

/// The checklist. `None` when the human leaves with Esc or Ctrl+C.
fn choose(offered: &[Desktop], data: &Path) -> Result<Option<Vec<Desktop>>> {
    let mut checklist = cliclack::multiselect(
        "Which desktops should keep Torii's windows on top and centred? \
         (space ticks, enter applies; unticking one removes it)",
    )
    .required(false)
    .initial_values(
        offered
            .iter()
            .copied()
            .filter(|desktop| desktop.installed(data))
            .collect(),
    );
    for &desktop in offered {
        let note = match (desktop.installed(data), desktop.found()) {
            (true, true) => "set up",
            (true, false) => "set up, but no longer on this machine",
            (false, _) => "found",
        };
        checklist = checklist.item(desktop, desktop.name(), note);
    }
    match checklist.interact() {
        Ok(wanted) => Ok(Some(wanted)),
        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => Ok(None),
        Err(error) => Err(Error::Usage(format!("the checklist failed: {error}"))),
    }
}

fn report(desktop: Desktop, outcome: Result<Outcome>) {
    let name = desktop.name();
    let _ = match outcome {
        Ok(Outcome::Done(message)) => cliclack::log::success(format!("{name}: {message}")),
        Ok(Outcome::Unchanged(message)) => cliclack::log::info(format!("{name}: {message}")),
        Ok(Outcome::Warning(message)) => cliclack::log::warning(format!("{name}: {message}")),
        Err(error) => cliclack::log::error(format!("{name}: {error}")),
    };
}
