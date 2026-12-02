//! Messages to the human, on stderr: what a command did, what to look at,
//! what went wrong.
//!
//! In a terminal they carry the symbols and colors of `cliclack`, which the
//! interactive commands use (◆ done, ● note, ▲ warning, ■ failure), without
//! its side rail: that only reads well between an intro and an outro. Outside
//! a terminal the text goes out as it is, so logs and tests see plain words.

use super::style::{self, Tone};

/// Something the command did.
pub fn done(message: impl AsRef<str>) {
    say("◆", Tone::Good, message.as_ref());
}

/// Something worth knowing, neither done nor wrong.
pub fn note(message: impl AsRef<str>) {
    say("●", Tone::Accent, message.as_ref());
}

/// Something that needs the human's attention.
pub fn warn(message: impl AsRef<str>) {
    say("▲", Tone::Warn, message.as_ref());
}

fn say(symbol: &str, tone: Tone, message: &str) {
    eprintln!("{}", line(symbol, tone, message, style::styled_on_stderr()));
}

fn line(symbol: &str, tone: Tone, message: &str, styled: bool) -> String {
    if styled {
        format!("{}  {message}", style::paint(symbol, tone, true))
    } else {
        message.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_outside_a_terminal() {
        assert_eq!(
            line("◆", Tone::Good, "Theme set to nord.", false),
            "Theme set to nord."
        );
    }

    #[test]
    fn a_symbol_in_color_in_a_terminal() {
        assert_eq!(
            line("◆", Tone::Good, "Theme set to nord.", true),
            "\x1b[32m◆\x1b[39m  Theme set to nord."
        );
    }
}
