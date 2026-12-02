//! How a Linux desktop names the prompt window.
//!
//! On Wayland a window carries no title or icon of its own for the task
//! switcher: the compositor (GNOME's mutter, KDE's KWin) takes the window's
//! `app_id` and looks up the desktop entry with that name, and from it the
//! application's name and icon. Without one the window is "Unknown" in Alt+Tab.
//! X11 does the same through `WM_CLASS` and `StartupWMClass`.
//!
//! Torii is a single binary with no package to drop the entry in place, so it
//! writes it under the human's own data directory, only when its content
//! differs: as a window opens, and on `torii desktop install`. That keeps it
//! right after `torii self upgrade` moves the binary. The entry is hidden from
//! the application menus: the prompt is not an application anyone starts by
//! hand.

use std::path::Path;

use super::files::write_if_changed;
use crate::error::Result;

/// The `app_id` the prompt window announces, and the desktop entry's file name.
pub(crate) const APP_ID: &str = "torii";

const ICON: &[u8] = include_bytes!("../../assets/torii-icon.png");

/// Write the desktop entry and its icon if they are missing or stale.
pub(super) fn write(data: &Path) -> Result<()> {
    let icon = data.join(APP_ID).join("torii-icon.png");
    let exec = std::env::current_exe().ok();
    write_if_changed(&icon, ICON)?;
    write_if_changed(
        &data
            .join("applications")
            .join(format!("{APP_ID}.desktop")),
        render(&icon, exec.as_deref()).as_bytes(),
    )?;
    Ok(())
}

fn render(icon: &Path, exec: Option<&Path>) -> String {
    let exec = exec.map_or_else(|| "torii".to_owned(), |path| quote(&path.to_string_lossy()));
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Torii\n\
         Comment=Approval window for agent calls through Torii\n\
         Exec={exec}\n\
         Icon={icon}\n\
         Terminal=false\n\
         NoDisplay=true\n\
         StartupWMClass={APP_ID}\n",
        icon = icon.display(),
    )
}

/// Quote an `Exec` program path as the Desktop Entry Specification asks:
/// inside double quotes, with `"`, `` ` ``, `$` and `\` escaped by a backslash,
/// and `%` doubled so it is not read as a field code.
fn quote(path: &str) -> String {
    let mut quoted = String::with_capacity(path.len() + 2);
    quoted.push('"');
    for character in path.chars() {
        match character {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(character);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_names_the_window_and_stays_out_of_menus() {
        let entry = render(
            Path::new("/home/h/.local/share/torii/torii-icon.png"),
            Some(Path::new("/home/h/.local/bin/torii")),
        );
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("\nName=Torii\n"));
        assert!(entry.contains("\nExec=\"/home/h/.local/bin/torii\"\n"));
        assert!(entry.contains("\nIcon=/home/h/.local/share/torii/torii-icon.png\n"));
        assert!(entry.contains("\nNoDisplay=true\n"));
        assert!(entry.contains(&format!("\nStartupWMClass={APP_ID}\n")));
    }

    #[test]
    fn exec_path_is_quoted_per_the_specification() {
        assert_eq!(quote(r#"/a b/$x`"\%"#), r#""/a b/\$x\`\"\\%%""#);
    }
}
