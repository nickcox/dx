//! `dx` resolves abbreviated directory queries to a single path, so `dx resolve p/s/m`
//! reaches `projects/sample/module` without typing it out.
//!
//! The binary calls [`run`] to process its arguments and exits with the returned status.
//!
//! ```no_run
//! let _: fn() -> i32 = dx::run;
//! ```

mod bookmarks;
mod cli;
mod common;
mod complete;
mod config;
mod frecency;
mod hooks;
mod menu;
mod resolve;
mod shell;
mod stacks;
#[cfg(test)]
mod test_support;

pub use cli::run;

/// Unsupported access for this package's integration tests and benchmarks only.
/// These items can change or disappear without notice.
#[doc(hidden)]
pub mod internal {
    // Benchmarks, some shared with integration tests.
    pub use crate::complete::cwd_relative_label;
    pub use crate::config::AppConfig;
    pub use crate::menu::ls_colors::{LsColorsConfig, parse_ls_colors};
    pub use crate::resolve::abbreviation::matches_segment;
    pub use crate::resolve::{ResolveQuery, Resolver};

    // Integration tests.
    pub use crate::complete::{CompletionMode, StackDirection, select_candidate};
    pub use crate::config::{ConfigError, config_path};
    pub use crate::menu::action::{TerminalGeometry, TerminalState};
    pub use crate::menu::{MenuAction, MenuMode, source_candidates_with_meta};
    pub use crate::resolve::{BookmarkSource, ResolveError};
    pub use crate::shell::{Shell, quote_path};
    pub use crate::stacks::SessionStack;
    pub use crate::stacks::storage::{
        DEFAULT_STALE_TTL, StorageError, cleanup_stale, session_directory, write_session,
    };
}
