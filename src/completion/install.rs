//! `torii autocomplete install`: a checklist of the shells on this machine.
//!
//! A shell already set up comes ticked. Applying installs every ticked one
//! and removes every unticked one that was set up. `--detected` skips the
//! questions and sets up every shell found, removing nothing: it is what the
//! installers run when there is no terminal to ask in.

use std::io::IsTerminal as _;

use super::shells::{Outcome, Setup, Shell};
use crate::error::{Error, Result};

pub(super) fn run(detected_only: bool) -> Result<()> {
    let ask = !detected_only;
    if ask && (!std::io::stdin().is_terminal() || !std::io::stderr().is_terminal()) {
        return Err(Error::Usage(
            "`torii autocomplete install` asks in a terminal; without one, run `torii autocomplete install --detected` to set up every shell found".into(),
        ));
    }
    let _ = cliclack::intro("Torii · tab completion");
    let offered = Shell::here()
        .filter_map(|shell| {
            let setup = shell.setup()?;
            (shell.found() || setup.installed()).then_some((shell, setup))
        })
        .collect::<Vec<_>>();
    for shell in Shell::here() {
        if !offered.iter().any(|(offered, _)| *offered == shell) {
            let _ = cliclack::log::remark(format!("{}: not found on this machine", shell.name()));
        }
    }
    if offered.is_empty() {
        let _ =
            cliclack::outro("Nothing to set up: none of bash, zsh, fish or PowerShell is here.");
        return Ok(());
    }

    let wanted = if ask {
        match choose(&offered)? {
            Some(wanted) => wanted,
            None => {
                let _ = cliclack::outro_cancel("Nothing changed.");
                return Ok(());
            }
        }
    } else {
        offered
            .iter()
            .filter(|(shell, _)| shell.found())
            .map(|(shell, _)| *shell)
            .collect()
    };

    for (shell, setup) in &offered {
        let outcome = if wanted.contains(shell) {
            setup.install()
        } else if setup.installed() && ask {
            setup.uninstall()
        } else {
            continue;
        };
        report(*shell, outcome);
    }
    let _ = cliclack::outro("Done. Open a new shell and try `torii <Tab>`.");
    Ok(())
}

/// The checklist. `None` when the human leaves with Esc or Ctrl+C.
fn choose(offered: &[(Shell, Setup)]) -> Result<Option<Vec<Shell>>> {
    let mut checklist = cliclack::multiselect(
        "Which shells should complete `torii` with Tab? \
         (space ticks, enter applies; unticking one removes it)",
    )
    .required(false)
    .initial_values(
        offered
            .iter()
            .filter(|(_, setup)| setup.installed())
            .map(|(shell, _)| *shell)
            .collect(),
    );
    for (shell, setup) in offered {
        let note = match (setup.installed(), shell.found()) {
            (true, true) => "set up",
            (true, false) => "set up, but no longer on this machine",
            (false, _) => "found",
        };
        checklist = checklist.item(*shell, shell.name(), note);
    }
    match checklist.interact() {
        Ok(wanted) => Ok(Some(wanted)),
        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => Ok(None),
        Err(error) => Err(Error::Usage(format!("the checklist failed: {error}"))),
    }
}

fn report(shell: Shell, outcome: Result<Outcome>) {
    let name = shell.name();
    let _ = match outcome {
        Ok(Outcome::Done(message)) => cliclack::log::success(format!("{name}: {message}")),
        Ok(Outcome::Unchanged(message)) => cliclack::log::info(format!("{name}: {message}")),
        Ok(Outcome::Warning(message)) => cliclack::log::warning(format!("{name}: {message}")),
        Err(error) => cliclack::log::error(format!("{name}: {error}")),
    };
}
