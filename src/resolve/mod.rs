//! Turns an abbreviated query into one directory. Bookmarks, the session stack
//! and search roots are consulted in a fixed precedence order, and an ambiguous
//! query is an error rather than a guess.
pub mod abbreviation;
mod bookmarks;
mod completion;
pub(crate) mod path_query;
mod pipeline;
pub mod precedence;
pub mod roots;
pub mod traversal;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use thiserror::Error;

pub use bookmarks::{BookmarkSource, NoBookmarks};

use crate::config::{AppConfig, ConfigError};

#[derive(Debug, Clone)]
pub struct ResolveQuery<'a> {
    pub raw: &'a str,
    pub cwd: &'a Path,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolveResult {
    pub path: PathBuf,
}

#[derive(Debug, Error)]
pub enum ResolveError {
    #[error("query was empty")]
    EmptyQuery,
    #[error("target path does not exist: {0}")]
    PathNotFound(String),
    #[error("unsupported drive-relative query: {0}")]
    DriveRelativePath(String),
    #[error("failed to access {path}: {source}")]
    Filesystem {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("query is ambiguous ({} matches)", .candidates.len())]
    Ambiguous { candidates: Vec<PathBuf> },
    #[error("unable to resolve query")]
    NotFound,
}

/// Holds the two settings resolution reads, rather than the whole [`AppConfig`],
/// so nothing can reach through the resolver for unrelated configuration.
#[derive(Debug)]
pub struct Resolver {
    search_roots: Vec<PathBuf>,
    case_sensitive: bool,
    bookmarks: Box<dyn BookmarkSource>,
}

#[derive(Debug, Clone)]
pub struct CompletionCandidates {
    pub paths: Vec<PathBuf>,
    pub has_more: bool,
}

impl CompletionCandidates {
    /// Truncates to `limit`, recording whether anything was dropped.
    pub fn limited(paths: Vec<PathBuf>, limit: Option<usize>) -> Self {
        let (paths, has_more) = crate::common::truncate_with_has_more(paths, limit);
        Self { paths, has_more }
    }

    pub fn empty() -> Self {
        Self {
            paths: Vec::new(),
            has_more: false,
        }
    }
}

impl Resolver {
    pub fn from_environment() -> Result<Self, ConfigError> {
        Ok(Self::from_config(&AppConfig::load()?))
    }

    pub fn from_config(config: &AppConfig) -> Self {
        Self::with_bookmarks(config.clone(), crate::bookmarks::StoredBookmarks::new())
    }

    /// A resolver that never consults bookmarks.
    pub fn without_bookmarks(config: AppConfig) -> Self {
        Self::with_bookmarks(config, NoBookmarks)
    }

    pub fn with_bookmarks(config: AppConfig, bookmarks: impl BookmarkSource + 'static) -> Self {
        Self {
            search_roots: config.search_roots,
            case_sensitive: config.resolve.case_sensitive,
            bookmarks: Box::new(bookmarks),
        }
    }
}

pub(crate) fn absolute_cwd(path: Option<&Path>) -> Result<PathBuf, ResolveError> {
    if let Some(path) = path.filter(|p| p.is_absolute()) {
        return Ok(path.to_path_buf());
    }
    let mut cwd = std::env::current_dir().map_err(|source| ResolveError::Filesystem {
        path: PathBuf::from("."),
        source,
    })?;
    let Some(path) = path else { return Ok(cwd) };
    cwd.push(path);
    if !cwd.is_absolute() {
        return Err(ResolveError::DriveRelativePath(path.display().to_string()));
    }
    Ok(cwd)
}

pub(super) fn normalized_root_key(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| traversal::normalize_path(path))
}

pub(super) fn build_effective_roots(cwd: &Path, configured_roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut roots = Vec::new();

    for root in configured_roots {
        let root = cwd.join(root);
        // Windows drive-relative paths remain relative after joining.
        if root.is_absolute() && seen.insert(normalized_root_key(&root)) {
            roots.push(root);
        }
    }

    let cwd_key = normalized_root_key(cwd);
    if seen.insert(cwd_key) {
        roots.push(cwd.to_path_buf());
    }

    roots
}

pub(super) fn prepare_candidates(candidates: &mut Vec<PathBuf>, max: Option<usize>) {
    candidates.sort_by(|left, right| {
        left.components()
            .count()
            .cmp(&right.components().count())
            .then_with(|| left.as_os_str().cmp(right.as_os_str()))
    });
    candidates.dedup();
    if let Some(max) = max {
        candidates.truncate(max);
    }
}

/// Keep leading traversal components in the search root, not in the list of
/// names to abbreviate. A missing home directory cannot fall back to cwd.
fn anchored_search(cwd: &Path, query: path_query::PathQuery<'_>) -> Option<(PathBuf, String)> {
    use path_query::QueryKind;
    let mut root = match query.kind {
        QueryKind::Home => precedence::resolve_home("~")?,
        QueryKind::ExplicitRelative => cwd.to_path_buf(),
        QueryKind::Absolute | QueryKind::RootRelative => query.root_anchor(cwd)?,
        QueryKind::Plain | QueryKind::DriveRelative => return None,
    };
    let segments = query.fallback_segments();
    let mut rest = segments.as_slice();
    while let [head @ ("." | ".."), tail @ ..] = rest {
        if *head == ".." {
            root.pop();
        }
        rest = tail;
    }
    (!rest.is_empty()).then(|| (root, rest.join(std::path::MAIN_SEPARATOR_STR)))
}

#[derive(Debug, Clone)]
pub(super) struct PreparedQuery {
    pub effective_query: String,
    pub direct_dir: Option<PathBuf>,
    pub effective_roots: Vec<PathBuf>,
    pub is_plain: bool,
}

pub(super) fn prepare_search_query(
    cwd: &Path,
    configured_roots: &[PathBuf],
    raw_query: &str,
) -> Result<PreparedQuery, ResolveError> {
    if raw_query.is_empty() {
        return Err(ResolveError::EmptyQuery);
    }

    let query = path_query::PathQuery::new(raw_query);
    if query.kind == path_query::QueryKind::DriveRelative {
        return Err(ResolveError::DriveRelativePath(raw_query.to_string()));
    }

    let mut direct_dir = None;

    #[cfg(windows)]
    let step_up_alias = traversal::resolve_step_up(cwd, raw_query).is_some();
    #[cfg(not(windows))]
    let step_up_alias = false;

    if !step_up_alias
        && let Some(path) =
            precedence::resolve_direct(cwd, query).map_err(|source| ResolveError::Filesystem {
                path: PathBuf::from(raw_query),
                source,
            })?
    {
        let is_dir = match std::fs::metadata(&path) {
            Ok(metadata) => metadata.is_dir(),
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => false,
            Err(source) => {
                return Err(ResolveError::Filesystem {
                    path: path.clone(),
                    source,
                });
            }
        };
        if is_dir {
            direct_dir = Some(path);
        } else if !query.is_filesystem_prefix() {
            return Err(ResolveError::PathNotFound(path.display().to_string()));
        }
    }

    let is_plain = query.kind == path_query::QueryKind::Plain;
    let (effective_roots, effective_query) = if is_plain {
        (
            build_effective_roots(cwd, configured_roots),
            raw_query.to_string(),
        )
    } else if direct_dir.is_some() {
        // Resolution returns this directory. Completion already listed it.
        (Vec::new(), String::new())
    } else {
        let (root, rest) = anchored_search(cwd, query)
            .ok_or_else(|| ResolveError::PathNotFound(raw_query.to_string()))?;
        (vec![root], rest)
    };
    Ok(PreparedQuery {
        effective_query,
        direct_dir,
        effective_roots,
        is_plain,
    })
}

/// Abbreviation matches first, falling back to a root scan only when the
/// abbreviation pass finds nothing.
///
/// `on_error` decides whether an unreadable directory is skipped or surfaced —
/// the single knob that separates completion from resolution.
pub(super) fn resolve_search_candidates(
    effective_roots: &[PathBuf],
    query: &str,
    case_sensitive: bool,
    on_error: traversal::OnIoError,
) -> Result<Vec<PathBuf>, ResolveError> {
    let mut candidates =
        abbreviation::resolve_abbreviation(effective_roots, query, case_sensitive, on_error)
            .map_err(filesystem_error)?;
    if candidates.is_empty() {
        candidates = roots::resolve_fallbacks(effective_roots, query, case_sensitive, on_error)
            .map_err(filesystem_error)?;
    }
    Ok(candidates)
}

fn filesystem_error((path, source): traversal::TraversalError) -> ResolveError {
    ResolveError::Filesystem { path, source }
}
