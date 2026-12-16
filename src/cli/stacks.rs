//! `dx stack`, `dx back` and `dx forward` — recording and replaying the
//! per-session navigation history.

use std::env;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand, ValueEnum, ValueHint};

use crate::common;
use crate::complete;
use crate::stacks::{SessionStack, StackError, storage};

use super::{CliError, CommandResult, PathOutput, output};

#[derive(Debug, Subcommand)]
pub enum StackCommand {
    Push(StackPushCommand),
    /// Step back through the session's history, the way `back` does.
    Back(StackStepCommand),
    /// Step forward again, the way `forward` does.
    Forward(StackStepCommand),
}

/// Which half of a session's history to act on.
///
/// Named for the direction of travel rather than the stack operation, so that
/// `dx stack`, `dx complete stack` and the generated `back`/`forward` commands
/// all use one vocabulary.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum StackListDirection {
    Back,
    Forward,
    Both,
}

#[derive(Debug, Args)]
pub struct StackPushCommand {
    #[arg(value_hint = ValueHint::DirPath)]
    pub path: String,
    #[arg(long)]
    pub session: Option<String>,
}

#[derive(Debug, Args)]
pub struct StackStepCommand {
    #[arg(long)]
    pub session: Option<String>,
    #[arg(long)]
    pub target: Option<String>,
    /// Print the destination without changing session history
    #[arg(long)]
    pub preview: bool,
}

#[derive(Debug, Args)]
pub struct StackCommandArgs {
    #[arg(long)]
    pub list: bool,

    #[arg(long)]
    pub clear: bool,

    #[arg(long, value_enum, default_value_t = StackListDirection::Both)]
    pub direction: StackListDirection,

    #[arg(long)]
    pub json: bool,

    #[arg(long)]
    pub session: Option<String>,

    #[command(subcommand)]
    pub command: Option<StackCommand>,
}

pub fn run_stack(args: StackCommandArgs, output: PathOutput) -> CommandResult {
    if let Some(command) = args.command {
        if args.list || args.clear {
            return Err(CliError::StackFlagsWithSubcommand.into());
        }

        // Keep both parsed values so a conflicting ID cannot silently replace the first.
        let child = match &command {
            StackCommand::Push(cmd) => cmd.session.as_deref(),
            StackCommand::Back(cmd) | StackCommand::Forward(cmd) => cmd.session.as_deref(),
        };
        let non_blank = |id: &&str| !id.trim().is_empty();
        let parent = args.session.as_deref().filter(non_blank);
        let child = child.filter(non_blank);
        if parent.is_some() && child.is_some() && parent != child {
            return Err(CliError::ConflictingStackSessions.into());
        }

        let session = parent.or(child);
        return match &command {
            StackCommand::Push(cmd) => run_push(&cmd.path, session, output),
            StackCommand::Back(cmd) => {
                run_step(session, cmd, complete::StackDirection::Back, output)
            }
            StackCommand::Forward(cmd) => {
                run_step(session, cmd, complete::StackDirection::Forward, output)
            }
        };
    }

    if args.list && args.clear {
        return Err(CliError::StackListAndClear.into());
    }

    if args.list {
        return run_list(args.direction, args.json, args.session.as_deref());
    }

    if args.clear {
        return run_clear(args.direction, args.session.as_deref()).map_err(Into::into);
    }

    Err(CliError::StackNoAction.into())
}

fn run_push(path: &str, cli_session: Option<&str>, output: PathOutput) -> CommandResult {
    let session_id = resolve_session_id(cli_session)?;
    let target = resolve_absolute_path(path)?;
    output.validate(&target)?;

    let dir = storage::session_directory();
    let output = storage::update_session(&dir, &session_id, |stack| {
        stack.push(target).map_err(CliError::from)
    })?;

    output::line(output.display())
}

fn run_step(
    cli_session: Option<&str>,
    cmd: &StackStepCommand,
    direction: complete::StackDirection,
    output: PathOutput,
) -> CommandResult {
    let target = cmd.target.as_deref().map(Path::new);
    if let Some(path) = target {
        output.validate(path)?;
        if !path.is_absolute() {
            return Err(CliError::StackTargetNotAbsolute(path.display().to_string()).into());
        }
    }
    let session_id = resolve_session_id(cli_session)?;
    let dir = storage::session_directory();
    let apply = |stack: &mut SessionStack| -> Result<PathBuf, CliError> {
        // Find the actual stored destination before moving any entries.
        let (history, empty) = match direction {
            complete::StackDirection::Back => (&stack.undo, StackError::NothingToUndo),
            complete::StackDirection::Forward => (&stack.redo, StackError::NothingToRedo),
        };
        let mut entries = history.iter().rev().enumerate();
        let (offset, path) = match target {
            Some(target) => entries
                .find(|(_, path)| *path == target)
                .ok_or_else(|| CliError::StackTargetUnreachable(target.to_owned()))?,
            None => entries.next().ok_or(empty)?,
        };
        output.validate(path)?;
        let path = path.clone();
        if !cmd.preview {
            let step = match direction {
                complete::StackDirection::Back => SessionStack::undo,
                complete::StackDirection::Forward => SessionStack::redo,
            };
            for _ in 0..=offset {
                step(stack)?;
            }
        }
        Ok(path)
    };
    let path = if cmd.preview {
        apply(&mut storage::read_session(&dir, &session_id)?)?
    } else {
        storage::update_session(&dir, &session_id, apply)?
    };
    output::line(path.display())
}

pub fn run_list(
    direction: StackListDirection,
    json: bool,
    cli_session: Option<&str>,
) -> CommandResult {
    let session_id = resolve_session_id(cli_session)?;
    let dir = storage::session_directory();
    let stack = storage::read_session(&dir, &session_id)?;

    let mut paths = Vec::new();
    if matches!(
        direction,
        StackListDirection::Back | StackListDirection::Both
    ) {
        paths.extend(stack.undo.iter().rev().cloned());
    }
    if matches!(
        direction,
        StackListDirection::Forward | StackListDirection::Both
    ) {
        paths.extend(stack.redo.iter().rev().cloned());
    }

    if json {
        let payload = complete::format_json(&paths).map_err(CliError::StackJson)?;
        output::line(payload)
    } else {
        output::text(&complete::format_plain(&paths))
    }
}

pub fn run_clear(direction: StackListDirection, cli_session: Option<&str>) -> Result<(), CliError> {
    let session_id = resolve_session_id(cli_session)?;
    let dir = storage::session_directory();
    storage::update_session(&dir, &session_id, |stack| {
        if matches!(
            direction,
            StackListDirection::Back | StackListDirection::Both
        ) {
            stack.undo.clear();
        }
        if matches!(
            direction,
            StackListDirection::Forward | StackListDirection::Both
        ) {
            stack.redo.clear();
        }

        Ok(())
    })
}

fn resolve_session_id(cli_session: Option<&str>) -> Result<String, CliError> {
    common::resolve_session(cli_session).ok_or(CliError::MissingSessionId)
}

fn resolve_absolute_path(raw: &str) -> Result<PathBuf, CliError> {
    let input = PathBuf::from(raw);
    if input.as_os_str().is_empty() {
        return Err(CliError::StackPushEmptyPath);
    }
    if input.is_absolute() {
        return Ok(input);
    }

    let cwd = env::current_dir().map_err(CliError::StackPushCurrentDir)?;
    Ok(cwd.join(input))
}
