//! Where each shell finds Torii's completion, and what installing it writes.
//!
//! - bash: a file in the bash-completion user folder, which bash-completion
//!   loads on the first Tab; without that package, a block in `~/.bashrc`
//!   sources the file instead.
//! - zsh: a `_torii` function in Torii's data folder, and a block in
//!   `~/.zshrc` that puts the folder on `fpath` and registers it.
//! - fish: a file in fish's own completions folder, loaded on demand.
//! - PowerShell 7 and Windows PowerShell: a script in Torii's data folder, and
//!   a block in the profile (`$PROFILE`) that dot-sources it.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::Result;
use crate::home_files::{
    has_block, on_path, remove_file, with_block, without_block, write_if_changed,
};

const BASH: &str = include_str!("../../assets/completion/torii.bash");
const ZSH: &str = include_str!("../../assets/completion/_torii");
const FISH: &str = include_str!("../../assets/completion/torii.fish");
const POWERSHELL: &str = include_str!("../../assets/completion/torii.ps1");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shell {
    Bash,
    Zsh,
    Fish,
    PowerShell7,
    WindowsPowerShell5,
}

impl Shell {
    pub(super) const ALL: [Shell; 5] = [
        Shell::Bash,
        Shell::Zsh,
        Shell::Fish,
        Shell::PowerShell7,
        Shell::WindowsPowerShell5,
    ];

    /// The shells worth mentioning on this system: Windows PowerShell only
    /// exists on Windows.
    pub(super) fn here() -> impl Iterator<Item = Shell> {
        Self::ALL
            .into_iter()
            .filter(|shell| cfg!(windows) || *shell != Shell::WindowsPowerShell5)
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Shell::Bash => "bash",
            Shell::Zsh => "zsh",
            Shell::Fish => "fish",
            Shell::PowerShell7 => "PowerShell 7",
            Shell::WindowsPowerShell5 => "Windows PowerShell",
        }
    }

    fn program(self) -> &'static str {
        match self {
            Shell::Bash => "bash",
            Shell::Zsh => "zsh",
            Shell::Fish => "fish",
            Shell::PowerShell7 => "pwsh",
            Shell::WindowsPowerShell5 => "powershell",
        }
    }

    pub(super) fn found(self) -> bool {
        on_path(self.program())
    }

    /// Where everything goes for this shell, worked out once: PowerShell's
    /// profile path is asked of PowerShell itself.
    pub(super) fn setup(self) -> Option<Setup> {
        let torii_dir = torii_data()?.join("completion");
        let setup = match self {
            Shell::Bash => {
                let script = unix_data()?
                    .join("bash-completion")
                    .join("completions")
                    .join("torii");
                let startup = (!bash_completion_present()).then(|| {
                    (
                        dirs::home_dir().map(|home| home.join(".bashrc")),
                        format!("[ -f {0} ] && . {0}", sh_quote(&script)),
                    )
                });
                Setup::new(script, BASH, startup)
            }
            Shell::Zsh => {
                let dir = torii_dir.join("zsh");
                let zdotdir = std::env::var_os("ZDOTDIR")
                    .map(PathBuf::from)
                    .or_else(dirs::home_dir);
                let body = format!(
                    "fpath=({} $fpath)\n\
                     if (( $+functions[compdef] )); then autoload -Uz _torii && compdef _torii torii; \
                     else autoload -Uz compinit && compinit; fi",
                    sh_quote(&dir)
                );
                Setup::new(
                    dir.join("_torii"),
                    ZSH,
                    Some((zdotdir.map(|dir| dir.join(".zshrc")), body)),
                )
            }
            Shell::Fish => Setup::new(
                config_home()?
                    .join("fish")
                    .join("completions")
                    .join("torii.fish"),
                FISH,
                None,
            ),
            Shell::PowerShell7 | Shell::WindowsPowerShell5 => {
                let script = torii_dir.join("torii.ps1");
                let body = format!(". {}", ps_quote(&script));
                Setup::new(script, POWERSHELL, Some((self.profile(), body)))
            }
        };
        Some(setup)
    }

    /// The profile PowerShell itself reports, or its usual place.
    fn profile(self) -> Option<PathBuf> {
        let reported = Command::new(self.program())
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$PROFILE.CurrentUserCurrentHost",
            ])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
            .filter(|path| !path.is_empty())
            .map(PathBuf::from);
        reported.or_else(|| match self {
            Shell::WindowsPowerShell5 => dirs::document_dir().map(|docs| {
                docs.join("WindowsPowerShell")
                    .join("Microsoft.PowerShell_profile.ps1")
            }),
            _ if cfg!(windows) => dirs::document_dir().map(|docs| {
                docs.join("PowerShell")
                    .join("Microsoft.PowerShell_profile.ps1")
            }),
            _ => config_home().map(|config| {
                config
                    .join("powershell")
                    .join("Microsoft.PowerShell_profile.ps1")
            }),
        })
    }
}

/// What installing completion for one shell writes.
pub(super) struct Setup {
    script: PathBuf,
    content: &'static str,
    /// The startup file and the block it needs, when the shell needs one. The
    /// path is `None` when it could not be worked out.
    startup: Option<(Option<PathBuf>, String)>,
}

/// What installing or removing did, in words for the human.
pub(super) enum Outcome {
    Done(String),
    Unchanged(String),
    Warning(String),
}

impl Setup {
    fn new(
        script: PathBuf,
        content: &'static str,
        startup: Option<(Option<PathBuf>, String)>,
    ) -> Self {
        Self {
            script,
            content,
            startup,
        }
    }

    pub(super) fn installed(&self) -> bool {
        self.script.is_file()
    }

    pub(super) fn current(&self) -> bool {
        let script =
            std::fs::read(&self.script).is_ok_and(|bytes| bytes == self.content.as_bytes());
        let startup = match &self.startup {
            None => true,
            Some((Some(path), body)) => {
                std::fs::read_to_string(path).is_ok_and(|text| has_block(&text, body))
            }
            Some((None, _)) => false,
        };
        script && startup
    }

    pub(super) fn install(&self) -> Result<Outcome> {
        let was_current = self.current();
        write_if_changed(&self.script, self.content.as_bytes())?;
        if let Some((path, body)) = &self.startup {
            let Some(path) = path else {
                return Ok(Outcome::Warning(format!(
                    "script written to {}, but its startup file could not be found; load it from there",
                    self.script.display()
                )));
            };
            let text = match read_startup(path) {
                Ok(text) => text,
                Err(reason) => {
                    return Ok(Outcome::Warning(format!(
                        "{reason}; add these lines to {} yourself:\n{body}",
                        path.display()
                    )))
                }
            };
            write_if_changed(path, with_block(&text, body).as_bytes())?;
        }
        Ok(if was_current {
            Outcome::Unchanged("already installed".into())
        } else {
            Outcome::Done("installed; open a new shell to use it".into())
        })
    }

    pub(super) fn uninstall(&self) -> Result<Outcome> {
        remove_file(&self.script)?;
        if let Some((Some(path), _)) = &self.startup {
            if let Ok(text) = read_startup(path) {
                if let Some(cleaned) = without_block(&text) {
                    write_if_changed(path, cleaned.as_bytes())?;
                }
            }
        }
        Ok(Outcome::Done("removed".into()))
    }
}

/// A startup file as text: empty when it does not exist yet. One that is not
/// UTF-8 (Windows PowerShell may save UTF-16) is left untouched.
fn read_startup(path: &Path) -> std::result::Result<String, String> {
    match std::fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map_err(|_| format!("{} is not UTF-8, so Torii leaves it alone", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(format!("{} could not be read: {error}", path.display())),
    }
}

fn bash_completion_present() -> bool {
    [
        "/usr/share/bash-completion/bash_completion",
        "/etc/bash_completion",
        "/usr/local/share/bash-completion/bash_completion",
        "/opt/homebrew/share/bash-completion/bash_completion",
        "/opt/homebrew/etc/profile.d/bash_completion.sh",
    ]
    .iter()
    .any(|path| Path::new(path).is_file())
}

/// `$XDG_DATA_HOME`, or `~/.local/share` when it is unset or not absolute.
fn unix_data() -> Option<PathBuf> {
    xdg("XDG_DATA_HOME").or_else(|| dirs::home_dir().map(|home| home.join(".local").join("share")))
}

/// `$XDG_CONFIG_HOME`, or `~/.config` when it is unset or not absolute.
fn config_home() -> Option<PathBuf> {
    xdg("XDG_CONFIG_HOME").or_else(|| dirs::home_dir().map(|home| home.join(".config")))
}

fn xdg(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// Torii's own data folder: the XDG one on Unix, the roaming app data on
/// Windows.
fn torii_data() -> Option<PathBuf> {
    if cfg!(windows) {
        dirs::data_dir().map(|data| data.join("torii"))
    } else {
        unix_data().map(|data| data.join("torii"))
    }
}

/// A path as one POSIX shell word.
fn sh_quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}

/// A path as one PowerShell word.
fn ps_quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_quoted_for_their_shell() {
        assert_eq!(sh_quote(Path::new("/a b/it's")), r"'/a b/it'\''s'");
        assert_eq!(ps_quote(Path::new(r"C:\a b\it's")), r"'C:\a b\it''s'");
    }

    #[test]
    fn install_and_uninstall_keep_the_rest_of_the_startup_file() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("comp").join("_torii");
        let rc = dir.path().join(".zshrc");
        std::fs::write(&rc, "export EDITOR=vim\n").unwrap();
        let setup = Setup::new(
            script.clone(),
            "script",
            Some((Some(rc.clone()), "fpath=(x $fpath)".into())),
        );
        assert!(!setup.installed());
        assert!(matches!(setup.install().unwrap(), Outcome::Done(_)));
        assert!(setup.installed() && setup.current());
        assert!(matches!(setup.install().unwrap(), Outcome::Unchanged(_)));
        let text = std::fs::read_to_string(&rc).unwrap();
        assert!(text.starts_with("export EDITOR=vim\n") && text.contains("fpath=(x $fpath)"));
        setup.uninstall().unwrap();
        assert!(!script.exists());
        assert_eq!(std::fs::read_to_string(&rc).unwrap(), "export EDITOR=vim\n");
    }

    #[test]
    fn a_startup_file_that_is_not_utf8_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("profile.ps1");
        std::fs::write(&profile, [0xff, 0xfe, b'x', 0]).unwrap();
        let setup = Setup::new(
            dir.path().join("torii.ps1"),
            "script",
            Some((Some(profile.clone()), ". 'x'".into())),
        );
        assert!(matches!(setup.install().unwrap(), Outcome::Warning(_)));
        assert_eq!(std::fs::read(&profile).unwrap(), [0xff, 0xfe, b'x', 0]);
    }

    #[test]
    fn every_script_calls_back_into_torii() {
        for script in [BASH, ZSH, FISH, POWERSHELL] {
            assert!(script.contains("__complete"));
            assert!(script.contains("--cur="));
        }
    }
}
