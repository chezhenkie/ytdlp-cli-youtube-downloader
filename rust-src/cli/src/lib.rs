//! ytsumrizer - native implementation of the ytsumrizer specification.
//!
//! Ported layer by layer from the pre-rust python line (v1.5.0, since
//! removed from the tree): every ported function was byte-compared
//! against it while the oracle layer lived (specsheet NFR-4; the oracle
//! layer is retired). Layer names follow specsheet section 4: term,
//! config, resolve, args, exec, update, ui.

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
