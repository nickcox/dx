//! `dx` resolves abbreviated directory queries to a single path, so `dx resolve p/s/m`
//! reaches `projects/sample/module` without typing it out.
//!
//! The binary is a thin shell over this library: [`cli`] parses arguments and
//! maps errors to exit codes, and everything it prints is consumed by a shell
//! hook that `dx init` generates.
//!
//! [`resolve`] searches the filesystem and bookmarks using settings from
//! [`config`]. [`complete`] also offers separate completion sources for session
//! history ([`stacks`]) and zoxide. [`menu`] displays candidates interactively.
//! [`shell`] identifies the shells supported by the CLI.
//!
//! # Example
//!
//! ```no_run
//! use dx::resolve::{ResolveQuery, Resolver};
//!
//! let resolver = Resolver::from_environment()?;
//! let resolved = resolver.resolve(ResolveQuery {
//!     raw: "p/s",
//!     cwd: &std::env::current_dir()?,
//! })?;
//! println!("{}", resolved.path.display());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

pub(crate) mod bookmarks;
pub mod cli;
pub(crate) mod common;
pub mod complete;
pub mod config;
pub(crate) mod frecency;
pub(crate) mod hooks;
pub mod menu;
pub mod resolve;
pub mod shell;
pub mod stacks;
#[cfg(test)]
pub(crate) mod test_support;
