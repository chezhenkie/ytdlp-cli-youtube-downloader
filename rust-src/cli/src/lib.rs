//! ytsumrizer - native implementation of the ytsumrizer specification.
//!
//! The library holds the whole implementation behind the binary in
//! `main.rs`: archive, args, cli_args, clipboard, config, exec, menu,
//! net, printable_table, pyfs, pytext, resolve, rng, selftest,
//! settings_json, sha256, term, tty, ui, update and width_table
//! (`testfake` is test-only). Layer names follow specsheet section 4.

pub mod archive;
pub mod args;
pub mod cli_args;
pub mod clipboard;
pub mod config;
pub mod exec;
pub mod menu;
pub mod net;
pub mod printable_table;
pub mod pyfs;
pub mod pytext;
pub mod resolve;
pub mod rng;
pub mod selftest;
pub mod settings_json;
pub mod sha256;
pub mod term;
#[cfg(test)]
pub mod testfake;
pub mod tty;
pub mod ui;
pub mod update;
pub mod width_table;

/// Product version, single-sourced from this package's Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
