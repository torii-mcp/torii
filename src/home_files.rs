//! Files Torii writes into the human's own setup, outside its configuration:
//! desktop helpers and shell completion. Written only when they change, and
//! taken out cleanly, including the marked block a shell startup file holds.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Write `content` to `path` unless it already holds it. Returns whether the
/// file changed.
pub(crate) fn write_if_changed(path: &Path, content: &[u8]) -> Result<bool> {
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

/// Remove a file Torii wrote, if it is there.
pub(crate) fn remove_file(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(Error::Write {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Where `program` is on `PATH`, if it is. On Windows the `.exe` form counts.
pub(crate) fn find_on_path(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let names = if cfg!(windows) {
        vec![program.to_owned(), format!("{program}.exe")]
    } else {
        vec![program.to_owned()]
    };
    std::env::split_paths(&path).find_map(|dir| {
        names
            .iter()
            .map(|name| dir.join(name))
            .find(|candidate| is_executable(candidate))
    })
}

pub(crate) fn on_path(program: &str) -> bool {
    find_on_path(program).is_some()
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

const BLOCK_BEGIN: &str = "# >>> torii autocomplete >>>";
const BLOCK_END: &str = "# <<< torii autocomplete <<<";

/// The startup file text with Torii's marked block set to `body`: replaced
/// where it is, appended where it is not.
pub(crate) fn with_block(text: &str, body: &str) -> String {
    let block = format!("{BLOCK_BEGIN}\n{}\n{BLOCK_END}\n", body.trim_end());
    match block_range(text) {
        Some((start, end)) => format!("{}{block}{}", &text[..start], &text[end..]),
        None if text.is_empty() => block,
        None => {
            let separator = if text.ends_with('\n') { "\n" } else { "\n\n" };
            format!("{text}{separator}{block}")
        }
    }
}

/// The startup file text without Torii's marked block, and the blank line
/// that set it apart. `None` when there is no block.
pub(crate) fn without_block(text: &str) -> Option<String> {
    let (start, end) = block_range(text)?;
    let before = text[..start]
        .strip_suffix('\n')
        .map_or(&text[..start], |head| {
            if head.ends_with('\n') || head.is_empty() {
                head
            } else {
                &text[..start]
            }
        });
    Some(format!("{before}{}", &text[end..]))
}

pub(crate) fn has_block(text: &str, body: &str) -> bool {
    block_range(text).is_some_and(|(start, end)| {
        text[start..end] == format!("{BLOCK_BEGIN}\n{}\n{BLOCK_END}\n", body.trim_end())
    })
}

/// Byte range of the block, its end line's newline included.
fn block_range(text: &str) -> Option<(usize, usize)> {
    let start = text
        .match_indices(BLOCK_BEGIN)
        .map(|(index, _)| index)
        .find(|&index| index == 0 || text.as_bytes()[index - 1] == b'\n')?;
    let end_marker = start + text[start..].find(BLOCK_END)?;
    let mut end = end_marker + BLOCK_END.len();
    if text[end..].starts_with("\r\n") {
        end += 2;
    } else if text[end..].starts_with('\n') {
        end += 1;
    }
    Some((start, end))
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
        remove_file(&path).unwrap();
        remove_file(&path).unwrap();
    }

    #[test]
    fn a_block_is_appended_replaced_and_removed_cleanly() {
        let rc = "alias ll='ls -l'\n";
        let added = with_block(rc, "source x");
        assert_eq!(
            added,
            "alias ll='ls -l'\n\n# >>> torii autocomplete >>>\nsource x\n# <<< torii autocomplete <<<\n"
        );
        assert!(has_block(&added, "source x"));
        assert!(!has_block(&added, "source y"));
        let replaced = with_block(&added, "source y");
        assert_eq!(replaced.matches(BLOCK_BEGIN).count(), 1);
        assert!(has_block(&replaced, "source y"));
        assert_eq!(without_block(&replaced).unwrap(), rc);
        assert_eq!(without_block(rc), None);
    }

    #[test]
    fn a_block_in_the_middle_keeps_what_follows() {
        let rc = "a\n\n# >>> torii autocomplete >>>\nx\n# <<< torii autocomplete <<<\nb\n";
        assert_eq!(without_block(rc).unwrap(), "a\nb\n");
        assert_eq!(
            with_block("", "x"),
            "# >>> torii autocomplete >>>\nx\n# <<< torii autocomplete <<<\n"
        );
    }
}
