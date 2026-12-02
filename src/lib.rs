pub mod agents;
pub mod app;
pub mod audit;
pub mod completion;
pub mod config;
pub mod config_cli;
pub mod console;
pub mod control;
pub mod core;
#[cfg(target_os = "linux")]
pub mod desktop;
pub mod error;
pub mod help;
pub(crate) mod home_files;
pub mod jasper;
pub mod log_cli;
pub mod mcp;
pub mod policy;
pub mod providers;
pub mod runtime;
pub mod self_upgrade;
pub mod target_access;
pub mod targets;

pub use error::{Error, Result};
