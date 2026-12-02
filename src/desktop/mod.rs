//! `torii desktop`: how the prompt windows fit in a Linux desktop.
//!
//! Two things a window cannot do for itself on Wayland:
//!
//! - be named in the task switcher: the compositor reads it from a desktop
//!   entry named after the window's `app_id` (`entry`), which Torii writes on
//!   its own as a window opens;
//! - stay above the others and keep its centre as it grows: no Wayland request
//!   exists for either, so a small helper inside the window manager does it,
//!   one per desktop (`gnome`, `kde`). `torii desktop install` puts it in place.
//!
//! Every action is a verb: `install` (a checklist of the desktops found, with
//! the ones already set up ticked; unticking one removes it) and `status`.

mod entry;
mod files;
mod gnome;
mod install;
mod kde;
mod status;

use std::path::Path;

pub(crate) use entry::APP_ID;

use crate::error::{Error, Result};

/// Route `torii desktop <args>`.
pub fn run(args: &[String]) -> Result<()> {
    let words = args.iter().map(String::as_str).collect::<Vec<_>>();
    match words.as_slice() {
        ["install"] => install::run(false),
        ["install", "--detected"] => install::run(true),
        ["status" | "check"] => status::run(),
        _ => Err(Error::Usage(
            crate::help::nearest(&[&["desktop"], words.as_slice()].concat()).into(),
        )),
    }
}

/// What a prompt window does as it opens: keep the desktop entry and every
/// helper already installed up to date with this binary. A helper the human
/// did not install is left alone, and a failure never stops the window.
pub(crate) fn refresh() {
    let Some(data) = files::data_home() else {
        return;
    };
    let _ = entry::write(&data);
    for desktop in Desktop::ALL {
        if desktop.installed(&data) {
            let _ = desktop.refresh(&data);
        }
    }
}

/// The desktops Torii can set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Desktop {
    Gnome,
    Kde,
}

impl Desktop {
    const ALL: [Desktop; 2] = [Desktop::Gnome, Desktop::Kde];

    fn name(self) -> &'static str {
        match self {
            Desktop::Gnome => "GNOME",
            Desktop::Kde => "KDE Plasma",
        }
    }

    /// Whether the desktop is installed on this machine, used or not.
    fn found(self) -> bool {
        match self {
            Desktop::Gnome => gnome::found(),
            Desktop::Kde => kde::found(),
        }
    }

    fn installed(self, data: &Path) -> bool {
        match self {
            Desktop::Gnome => gnome::installed(data),
            Desktop::Kde => kde::installed(data),
        }
    }

    fn current(self, data: &Path) -> bool {
        match self {
            Desktop::Gnome => gnome::current(data),
            Desktop::Kde => kde::current(data),
        }
    }

    /// Whether the desktop has the helper turned on, when that can be read.
    fn enabled(self) -> Option<bool> {
        match self {
            Desktop::Gnome => gnome::enabled(),
            Desktop::Kde => kde::enabled(),
        }
    }

    fn refresh(self, data: &Path) -> Result<bool> {
        match self {
            Desktop::Gnome => gnome::refresh(data),
            Desktop::Kde => kde::refresh(data),
        }
    }

    fn install(self, data: &Path) -> Result<Outcome> {
        match self {
            Desktop::Gnome => gnome::install(data),
            Desktop::Kde => kde::install(data),
        }
    }

    fn uninstall(self, data: &Path) -> Result<Outcome> {
        match self {
            Desktop::Gnome => gnome::uninstall(data),
            Desktop::Kde => kde::uninstall(data),
        }
    }
}

/// What installing or removing a helper did, in words for the human.
#[derive(Debug)]
enum Outcome {
    Done(String),
    Unchanged(String),
    Warning(String),
}

/// A window this tall or shorter is folded to its title bar: the helpers keep
/// its top edge instead of its centre. The slack covers a border or rounding.
fn folded_max_height() -> String {
    format!("{}", crate::control::TITLE_BAR_HEIGHT as u32 + 10)
}

fn data_home() -> Result<std::path::PathBuf> {
    files::data_home().ok_or(Error::NoConfigDirectory)
}
