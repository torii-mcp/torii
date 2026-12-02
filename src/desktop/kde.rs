//! The KWin script that places Torii's windows on KDE Plasma 6 (see
//! `assets/desktop/kde/main.js`).
//!
//! It is turned on through `kwinrc` (`[Plugins] toriiEnabled`), and a running
//! KWin is asked over D-Bus to reload its configuration, which loads or drops
//! the script at once. A changed script is reloaded by turning it off and on.

use std::path::{Path, PathBuf};

use super::entry::APP_ID;
use super::files::{all_current, on_path, remove_dir, render, run, write_all};
use super::Outcome;
use crate::error::Result;

const ID: &str = "torii";

const SCRIPT: &str = include_str!("../../assets/desktop/kde/main.js");
const METADATA: &str = include_str!("../../assets/desktop/kde/metadata.json");

pub(super) fn found() -> bool {
    on_path("kwin_wayland") || on_path("kwin_x11")
}

fn dir(data: &Path) -> PathBuf {
    data.join("kwin").join("scripts").join(ID)
}

fn files() -> [(&'static str, String); 2] {
    let folded = super::folded_max_height();
    [
        (
            "contents/code/main.js",
            render(
                SCRIPT,
                &[("APP_ID", APP_ID), ("FOLDED_MAX_HEIGHT", &folded)],
            ),
        ),
        ("metadata.json", render(METADATA, &[("ID", ID)])),
    ]
}

pub(super) fn installed(data: &Path) -> bool {
    dir(data).join("metadata.json").is_file()
}

pub(super) fn current(data: &Path) -> bool {
    all_current(&dir(data), &files())
}

fn key() -> String {
    format!("{ID}Enabled")
}

pub(super) fn enabled() -> Option<bool> {
    run(
        "kreadconfig6",
        &["--file", "kwinrc", "--group", "Plugins", "--key", &key()],
    )
    .map(|value| value == "true")
}

/// Rewrite the files of a script already installed, when they are stale.
pub(super) fn refresh(data: &Path) -> Result<bool> {
    write_all(&dir(data), &files())
}

pub(super) fn install(data: &Path) -> Result<Outcome> {
    let was_installed = installed(data);
    let was_enabled = enabled() == Some(true);
    let changed = write_all(&dir(data), &files())?;
    if changed && was_enabled {
        // KWin keeps the script it loaded: drop it so the new one loads.
        set_enabled(false);
        reload();
    }
    if !set_enabled(true) {
        return Ok(Outcome::Warning(
            "files written, but `kwriteconfig6` could not enable it; enable \"Torii prompt windows\" in System Settings > Window Management > KWin Scripts".into(),
        ));
    }
    let loaded = reload();
    let when = if loaded {
        "KWin loaded it"
    } else {
        "KWin loads it at the next login"
    };
    Ok(match (was_installed, changed, was_enabled) {
        (false, _, _) => Outcome::Done(format!("installed; {when}")),
        (true, true, _) => Outcome::Done(format!("updated; {when}")),
        (true, false, false) => Outcome::Done(format!("enabled; {when}")),
        (true, false, true) => Outcome::Unchanged("already installed and enabled".into()),
    })
}

pub(super) fn uninstall(data: &Path) -> Result<Outcome> {
    set_enabled(false);
    reload();
    remove_dir(&dir(data))?;
    Ok(Outcome::Done("removed".into()))
}

fn set_enabled(enable: bool) -> bool {
    run(
        "kwriteconfig6",
        &[
            "--file",
            "kwinrc",
            "--group",
            "Plugins",
            "--key",
            &key(),
            "--type",
            "bool",
            if enable { "true" } else { "false" },
        ],
    )
    .is_some()
}

/// Ask a running KWin to reread its configuration. Returns whether one answered.
fn reload() -> bool {
    run(
        "dbus-send",
        &[
            "--session",
            "--print-reply",
            "--dest=org.kde.KWin",
            "/KWin",
            "org.kde.KWin.reconfigure",
        ],
    )
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_is_filled_in() {
        let files = files();
        let script = &files[0].1;
        assert!(script.contains(&format!("const APP_ID = \"{APP_ID}\";")));
        assert!(!script.contains("{{"), "a template hole was left unfilled");
        let metadata: serde_json::Value = serde_json::from_str(&files[1].1).unwrap();
        assert_eq!(metadata["KPlugin"]["Id"], ID);
        assert_eq!(metadata["KPackageStructure"], "KWin/Script");
    }

    #[test]
    fn refresh_writes_the_package_layout() {
        let data = tempfile::tempdir().unwrap();
        refresh(data.path()).unwrap();
        let root = dir(data.path());
        assert!(root.join("metadata.json").is_file());
        assert!(root.join("contents/code/main.js").is_file());
        assert!(installed(data.path()) && current(data.path()));
    }
}
