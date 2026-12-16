//! `dx resolve` — resolves one query and prints the path, plain or as JSON.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::resolve::{ResolveError, ResolveQuery, Resolver};

use super::{CliError, CommandResult, output};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResolveMode {
    Default,
    List,
    Json,
}

#[derive(Debug, Serialize)]
struct JsonOutput<'a> {
    status: &'a str,
    reason: Option<&'a str>,
    path: Option<String>,
    candidates: Option<Vec<String>>,
}

pub fn run_resolve(
    resolver: &Resolver,
    query: &str,
    list: bool,
    json: bool,
    output: super::PathOutput,
) -> CommandResult {
    let mode = if json {
        ResolveMode::Json
    } else if list {
        ResolveMode::List
    } else {
        ResolveMode::Default
    };

    let cwd = std::env::current_dir().map_err(CliError::ResolveCurrentDir)?;

    match resolver.resolve(ResolveQuery {
        raw: query,
        cwd: &cwd,
    }) {
        Ok(result) => {
            output.validate(&result.path)?;
            emit_success(&result.path, mode)
        }
        Err(error) => emit_error(error, mode),
    }
}

fn emit_success(path: &Path, mode: ResolveMode) -> CommandResult {
    match mode {
        ResolveMode::Default | ResolveMode::List => output::line(path.display()),
        ResolveMode::Json => output::line(to_json(&JsonOutput {
            status: "ok",
            reason: None,
            path: Some(path.display().to_string()),
            candidates: None,
        })?),
    }
}

/// Renders a failed resolution.
///
/// The machine-readable modes put the outcome on stdout and suppress the stderr
/// diagnostic, but the exit code is still non-zero: `dx resolve` exits 0 if and
/// only if the query resolved to exactly one directory. That leaves two ways to
/// tell ambiguity from a hard failure without parsing, and both are contract:
/// ambiguity writes stdout and leaves stderr empty, while a hard failure writes
/// stderr and leaves stdout empty.
///
/// Only ambiguity and not-found have a JSON vocabulary. Every other resolver
/// error falls through to a stderr diagnostic even under `--json`.
fn emit_error(error: ResolveError, mode: ResolveMode) -> CommandResult {
    match (mode, error) {
        (ResolveMode::Json, ResolveError::Ambiguous { candidates, .. }) => {
            output::line(to_json(&JsonOutput {
                status: "error",
                reason: Some("ambiguous"),
                path: None,
                candidates: Some(display_all(&candidates)),
            })?)?;
        }
        (ResolveMode::List, ResolveError::Ambiguous { candidates, .. }) => {
            output::emit(|out| {
                for candidate in candidates {
                    writeln!(out, "{}", candidate.display())?;
                }
                Ok(())
            })?;
        }
        (ResolveMode::Json, ResolveError::NotFound) => {
            output::line(to_json(&JsonOutput {
                status: "error",
                reason: Some("not_found"),
                path: None,
                candidates: None,
            })?)?;
        }
        (_, ResolveError::Ambiguous { candidates, .. }) => {
            return Err(CliError::AmbiguousResolve(candidates).into());
        }
        (_, other) => return Err(other.into()),
    }
    Err(CliError::ResolveReportedOnStdout.into())
}

fn to_json(payload: &JsonOutput<'_>) -> Result<String, CliError> {
    serde_json::to_string(payload).map_err(CliError::ResolveJson)
}

fn display_all(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect()
}
