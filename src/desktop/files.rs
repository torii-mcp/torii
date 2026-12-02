//! Where the desktop pieces live, and writing them only when they change.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Error, Result};

/// `$XDG_DATA_HOME`, or `~/.local/share` when it is unset or not absolute.
pub(super) fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| dirs::home_dir().map(|home| home.join(".local").join("share")))
}

/// Write `content` to `path` unless it already holds it. Returns whether the
/// file changed.
pub(super) fn write_if_changed(path: &Path, content: &[u8]) -> Result<bool> {
    if std::fs::read(path).is_ok_and(|current| current == content) {
        return Ok(false);
    }
    let write = |source| Error::Write {
        path: path.to_path_buf(),
        source,
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(write)?;
    }
    std::fs::write(path, content).map_err(write)?;
    Ok(true)
}

/// Whether every file under `dir` already holds what Torii would write.
pub(super) fn all_current(dir: &Path, files: &[(&str, String)]) -> bool {
    files
        .iter()
        .all(|(name, content)| std::fs::read(dir.join(name)).is_ok_and(|c| c == content.as_bytes()))
}

/// Write every file under `dir`. Returns whether any changed.
pub(super) fn write_all(dir: &Path, files: &[(&str, String)]) -> Result<bool> {
    let mut changed = false;
    for (name, content) in files {
        changed |= write_if_changed(&dir.join(name), content.as_bytes())?;
    }
    Ok(changed)
}

/// Remove a directory Torii wrote, if it is there.
pub(super) fn remove_dir(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(Error::Write {
            path: dir.to_path_buf(),
            source,
        }),
    }
}

/// Whether `program` is an executable file somewhere on `PATH`.
pub(super) fn on_path(program: &str) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            std::fs::metadata(dir.join(program))
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
    })
}

/// Run a desktop tool with its arguments as a vector, never through a shell.
/// Returns its stdout when it succeeds.
pub(super) fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Fill the `{{NAME}}` holes of an embedded template.
pub(super) fn render(template: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(template.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{{{{name}}}}}"), value)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_only_when_the_content_differs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a").join("b.txt");
        assert!(write_if_changed(&path, b"one").unwrap());
        assert!(!write_if_changed(&path, b"one").unwrap());
        assert!(write_if_changed(&path, b"two").unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
    }

    #[test]
    fn renders_every_hole() {
        assert_eq!(
            render("{{A}}-{{B}}-{{A}}", &[("A", "x"), ("B", "y")]),
            "x-y-x"
        );
    }

    #[test]
    fn current_only_when_every_file_matches() {
        let dir = tempfile::tempdir().unwrap();
        let files = [("x.js", "one".to_owned()), ("y.json", "two".to_owned())];
        assert!(!all_current(dir.path(), &files));
        write_all(dir.path(), &files).unwrap();
        assert!(all_current(dir.path(), &files));
        std::fs::write(dir.path().join("y.json"), "old").unwrap();
        assert!(!all_current(dir.path(), &files));
    }
}
