//! Emphasis on the console: bold and color, and only where a terminal will
//! show them. The colors are the ones `cliclack` uses in the interactive
//! commands, so a table, a message and a checklist read as one interface.

use std::io::IsTerminal;

const BOLD: &str = "\x1b[1m";
const NOT_BOLD: &str = "\x1b[22m";

/// What a word means, as color: green for what is allowed, on or done, red
/// for what is denied or failed, yellow for what needs attention, cyan for a
/// name to notice, dim for what is off or empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Good,
    Bad,
    Warn,
    Accent,
    Dim,
}

impl Tone {
    /// The escape that starts the tone and the one that ends only it.
    fn codes(self) -> (&'static str, &'static str) {
        match self {
            Tone::Good => ("\x1b[32m", "\x1b[39m"),
            Tone::Bad => ("\x1b[31m", "\x1b[39m"),
            Tone::Warn => ("\x1b[33m", "\x1b[39m"),
            Tone::Accent => ("\x1b[36m", "\x1b[39m"),
            Tone::Dim => ("\x1b[2m", "\x1b[22m"),
        }
    }

    /// The tone of a state word in a status column: `ALLOW`, `active`,
    /// `installed`, `not found`… A word it does not know has none.
    pub fn of_state(word: &str) -> Option<Tone> {
        let word = word.trim().to_ascii_lowercase();
        let tone = match word.as_str() {
            "allow" | "active" | "installed" | "found" | "yes" | "set up" | "enabled" | "done"
            | "ok" => Tone::Good,
            "deny" | "no" | "error" | "failed" | "expired" => Tone::Bad,
            "run" | "running" => Tone::Warn,
            "inactive" | "not installed" | "not found" | "-" | "none" | "human" => Tone::Dim,
            _ if word.starts_with("stale")
                || word.starts_with("incomplete")
                || word.starts_with("installed (not managed") =>
            {
                Tone::Warn
            }
            _ if word.starts_with("installed") => Tone::Good,
            _ if word.starts_with("not ") => Tone::Dim,
            _ => return None,
        };
        Some(tone)
    }
}

/// `text` in bold when `on`, untouched otherwise.
pub fn bold(text: &str, on: bool) -> String {
    if on {
        format!("{BOLD}{text}{NOT_BOLD}")
    } else {
        text.to_owned()
    }
}

/// `text` in `tone` when `on`, untouched otherwise.
pub fn paint(text: &str, tone: Tone, on: bool) -> String {
    if on && !text.is_empty() {
        let (start, end) = tone.codes();
        format!("{start}{text}{end}")
    } else {
        text.to_owned()
    }
}

/// Bold and color only reach a terminal that understands them: never a pipe
/// or a file, never with `NO_COLOR` or `TERM=dumb`.
pub fn bold_on_stdout() -> bool {
    styled(std::io::stdout().is_terminal(), Stream::Stdout)
}

/// The same for messages, which go to stderr.
pub fn styled_on_stderr() -> bool {
    styled(std::io::stderr().is_terminal(), Stream::Stderr)
}

#[derive(Clone, Copy)]
enum Stream {
    Stdout,
    Stderr,
}

fn styled(terminal: bool, stream: Stream) -> bool {
    if std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()) {
        return false;
    }
    if std::env::var_os("TERM").is_some_and(|value| value == "dumb") {
        return false;
    }
    terminal && console_takes_escapes(stream)
}

/// The Windows console shows escape sequences as text unless asked not to.
#[cfg(windows)]
fn console_takes_escapes(stream: Stream) -> bool {
    use windows_sys::Win32::System::Console::{
        GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
    };
    let which = match stream {
        Stream::Stdout => STD_OUTPUT_HANDLE,
        Stream::Stderr => STD_ERROR_HANDLE,
    };
    // SAFETY: plain Win32 calls on this process's own standard handle; `mode`
    // outlives the call that writes it.
    unsafe {
        let handle = GetStdHandle(which);
        let mut mode = 0;
        GetConsoleMode(handle, &mut mode) != 0
            && (mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0
                || SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0)
    }
}

#[cfg(not(windows))]
fn console_takes_escapes(_stream: Stream) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_wraps_only_when_on() {
        assert_eq!(bold("ID", true), "\x1b[1mID\x1b[22m");
        assert_eq!(bold("ID", false), "ID");
    }

    #[test]
    fn paint_wraps_only_when_on_and_not_empty() {
        assert_eq!(paint("ALLOW", Tone::Good, true), "\x1b[32mALLOW\x1b[39m");
        assert_eq!(paint("ALLOW", Tone::Good, false), "ALLOW");
        assert_eq!(paint("", Tone::Bad, true), "");
    }

    #[test]
    fn state_words_have_their_tone() {
        assert_eq!(Tone::of_state("ALLOW"), Some(Tone::Good));
        assert_eq!(Tone::of_state("DENY"), Some(Tone::Bad));
        assert_eq!(Tone::of_state("not found"), Some(Tone::Dim));
        assert_eq!(Tone::of_state("stale, run install"), Some(Tone::Warn));
        assert_eq!(
            Tone::of_state("installed (managed by Torii)"),
            Some(Tone::Good)
        );
        assert_eq!(
            Tone::of_state("installed (not managed by this Torii configuration)"),
            Some(Tone::Warn)
        );
        assert_eq!(
            Tone::of_state("not managed by Torii for opencode"),
            Some(Tone::Dim)
        );
        assert_eq!(Tone::of_state("kubectl"), None);
    }
}
