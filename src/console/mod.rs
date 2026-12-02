//! What the human control plane prints for a person to read: tables with a
//! header, messages on stderr, and bold and color that only reach a terminal.

pub mod say;
pub mod style;
pub mod table;

pub use table::Table;
