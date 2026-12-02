//! The GNOME Shell extension that places Torii's windows (see
//! `assets/desktop/gnome/extension.js`).
//!
//! It is enabled through the `org.gnome.shell enabled-extensions` key rather
//! than `gnome-extensions enable`: on Wayland a running GNOME Shell does not
//! see an extension installed after it started, and refuses to enable one it
//! does not know. The key is read at the next login, which loads it.

use std::path::{Path, PathBuf};

use super::entry::APP_ID;
use super::files::{all_current, on_path, remove_dir, render, run, write_all};
use super::Outcome;
use crate::error::Result;

pub(super) const UUID: &str = "torii@torii-mcp.github.io";

const EXTENSION: &str = include_str!("../../assets/desktop/gnome/extension.js");
const METADATA: &str = include_str!("../../assets/desktop/gnome/metadata.json");

const SCHEMA: &str = "org.gnome.shell";
const ENABLED: &str = "enabled-extensions";
const DISABLED: &str = "disabled-extensions";

pub(super) fn found() -> bool {
    on_path("gnome-shell")
}

fn dir(data: &Path) -> PathBuf {
    data.join("gnome-shell").join("extensions").join(UUID)
}

fn files() -> [(&'static str, String); 2] {
    let folded = super::folded_max_height();
    [
        (
            "extension.js",
            render(
                EXTENSION,
                &[("APP_ID", APP_ID), ("FOLDED_MAX_HEIGHT", &folded)],
            ),
        ),
        ("metadata.json", render(METADATA, &[("UUID", UUID)])),
    ]
}

pub(super) fn installed(data: &Path) -> bool {
    dir(data).join("metadata.json").is_file()
}

pub(super) fn current(data: &Path) -> bool {
    all_current(&dir(data), &files())
}

pub(super) fn enabled() -> Option<bool> {
    run("gsettings", &["get", SCHEMA, ENABLED]).map(|list| contains(&list, UUID))
}

/// Rewrite the files of an extension already installed, when they are stale.
pub(super) fn refresh(data: &Path) -> Result<bool> {
    write_all(&dir(data), &files())
}

pub(super) fn install(data: &Path) -> Result<Outcome> {
    let was_installed = installed(data);
    let changed = write_all(&dir(data), &files())?;
    let newly_enabled = set_enabled(true);
    let next_login = "log out and back in once so GNOME Shell loads it";
    Ok(match (was_installed, changed, newly_enabled) {
        (_, _, None) => Outcome::Warning(format!(
            "files written, but `gsettings` could not enable it; enable `{UUID}` in the Extensions app"
        )),
        (false, _, _) => Outcome::Done(format!("installed; {next_login}")),
        (true, true, _) => Outcome::Done(format!("updated; {next_login}")),
        (true, false, Some(true)) => Outcome::Done(format!("enabled; {next_login}")),
        (true, false, Some(false)) => Outcome::Unchanged("already installed and enabled".into()),
    })
}

pub(super) fn uninstall(data: &Path) -> Result<Outcome> {
    set_enabled(false);
    remove_dir(&dir(data))?;
    Ok(Outcome::Done(
        "removed; GNOME Shell lets it go at the next login".into(),
    ))
}

/// Add or drop the extension in the enabled list (and drop it from the
/// disabled one when enabling). Returns whether the enabled list changed, or
/// `None` when `gsettings` is not usable.
fn set_enabled(enable: bool) -> Option<bool> {
    let enabled = run("gsettings", &["get", SCHEMA, ENABLED])?;
    if enable {
        if let Some(disabled) = run("gsettings", &["get", SCHEMA, DISABLED]) {
            if let Some(list) = without(&disabled, UUID) {
                run("gsettings", &["set", SCHEMA, DISABLED, &list]);
            }
        }
    }
    let updated = if enable {
        with(&enabled, UUID)
    } else {
        without(&enabled, UUID)
    };
    match updated {
        Some(list) => run("gsettings", &["set", SCHEMA, ENABLED, &list]).map(|_| true),
        None => Some(false),
    }
}

/// The strings of a GVariant string array as `gsettings` prints it:
/// `['a', 'b']`, or `@as []` when empty.
fn items(list: &str) -> Vec<&str> {
    list.split('\'').skip(1).step_by(2).collect()
}

fn format(items: &[&str]) -> String {
    if items.is_empty() {
        return "@as []".into();
    }
    let quoted = items
        .iter()
        .map(|item| format!("'{item}'"))
        .collect::<Vec<_>>();
    format!("[{}]", quoted.join(", "))
}

fn contains(list: &str, uuid: &str) -> bool {
    items(list).contains(&uuid)
}

/// The list with `uuid` added, or `None` when it is already there.
fn with(list: &str, uuid: &str) -> Option<String> {
    let mut items = items(list);
    if items.contains(&uuid) {
        return None;
    }
    items.push(uuid);
    Some(format(&items))
}

/// The list without `uuid`, or `None` when it was not there.
fn without(list: &str, uuid: &str) -> Option<String> {
    let items = items(list);
    if !items.contains(&uuid) {
        return None;
    }
    let kept = items
        .into_iter()
        .filter(|item| *item != uuid)
        .collect::<Vec<_>>();
    Some(format(&kept))
}

/// Whether a file under this directory is ours, for tests.
#[cfg(test)]
fn file_names() -> Vec<&'static str> {
    files().iter().map(|(name, _)| *name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_edits_the_enabled_list() {
        assert!(items("@as []").is_empty());
        assert_eq!(items("['a@x', 'b@y']"), ["a@x", "b@y"]);
        assert_eq!(with("@as []", "t@z").unwrap(), "['t@z']");
        assert_eq!(with("['a@x']", "t@z").unwrap(), "['a@x', 't@z']");
        assert_eq!(with("['t@z']", "t@z"), None);
        assert_eq!(without("['a@x', 't@z']", "t@z").unwrap(), "['a@x']");
        assert_eq!(without("['t@z']", "t@z").unwrap(), "@as []");
        assert_eq!(without("['a@x']", "t@z"), None);
        assert!(contains("['a@x', 't@z']", "t@z"));
    }

    #[test]
    fn the_extension_is_filled_in() {
        let files = files();
        let script = &files[0].1;
        assert!(script.contains(&format!("const APP_ID = '{APP_ID}';")));
        assert!(!script.contains("{{"), "a template hole was left unfilled");
        let metadata: serde_json::Value = serde_json::from_str(&files[1].1).unwrap();
        assert_eq!(metadata["uuid"], UUID);
        assert_eq!(file_names(), ["extension.js", "metadata.json"]);
    }

    #[test]
    fn install_writes_and_uninstall_removes_the_files() {
        let data = tempfile::tempdir().unwrap();
        assert!(!installed(data.path()));
        refresh(data.path()).unwrap();
        assert!(installed(data.path()) && current(data.path()));
        remove_dir(&dir(data.path())).unwrap();
        assert!(!installed(data.path()));
    }
}
