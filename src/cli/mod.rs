//! Argument parsing and the single place errors become exit codes. Every
//! handler returns `Result<(), CliError>`; `run` is the only writer of stderr.
use clap::{CommandFactory, Parser, Subcommand, ValueHint};

use crate::config::AppConfig;
use crate::resolve::Resolver;
use crate::shell::Shell;

mod bookmarks;
mod complete;
mod error;
mod init;
mod menu;
mod resolve;
mod stacks;

pub use error::CliError;

#[derive(Debug, Parser)]
#[command(name = "dx", version, about = "Directory navigation helper")]
pub struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Resolve {
        #[arg(value_hint = ValueHint::DirPath)]
        query: String,
        #[arg(long)]
        list: bool,
        #[arg(long)]
        json: bool,
    },
    Init {
        shell: Shell,
        #[arg(long = "command-not-found")]
        command_not_found: bool,
        #[arg(long, conflicts_with = "native_menu")]
        menu: bool,
        #[arg(long = "native-menu", conflicts_with = "menu")]
        native_menu: bool,
    },
    Complete {
        #[command(subcommand)]
        command: complete::CompleteCommand,
    },
    Navigate {
        mode: complete::NavigateMode,
        selector: Option<String>,
        #[arg(long)]
        session: Option<String>,
    },
    Bookmarks {
        /// Output as JSON
        #[arg(long, global = true)]
        json: bool,
        #[command(subcommand)]
        command: Option<bookmarks::BookmarksCommand>,
    },
    Stack(stacks::StackCommandArgs),
    Menu(menu::MenuCommand),
}

pub fn completion_script(shell: Shell) -> String {
    use clap_complete::{generate, shells};

    let mut command = Cli::command();
    let mut output = Vec::new();
    match shell {
        Shell::Bash => generate(shells::Bash, &mut command, "dx", &mut output),
        Shell::Zsh => generate(shells::Zsh, &mut command, "dx", &mut output),
        Shell::Fish => generate(shells::Fish, &mut command, "dx", &mut output),
        Shell::Pwsh => {
            generate(shells::PowerShell, &mut command, "dx", &mut output);
        }
    }
    let script = String::from_utf8(output).expect("clap completion scripts are UTF-8");

    match shell {
        // Taken verbatim. `dx` deliberately exposes no hidden arguments, because
        // `clap_complete` ignores `Arg::hide` and would offer them as
        // completions — see `MenuCommand::psreadline_mode`.
        Shell::Bash | Shell::Zsh | Shell::Fish => script,
        // Clap's PowerShell script compares the final AST token with the
        // completion word. PowerShell may pass a differently quoted word, so
        // always treat the final token as the incomplete value. The `using`
        // statements it emits are relocated by the hook assembler rather than
        // rewritten away — see `hooks::pwsh::hoist_using_statements`.
        Shell::Pwsh => patch(
            script,
            "$element.Value -eq $wordToComplete)",
            "$i -eq ($commandElements.Count - 1))",
        ),
    }
}

/// Rewrites clap's generated completion script.
///
/// # Panics
///
/// Panics when `needle` is absent. A silently skipped replacement would ship a
/// subtly broken completion script; failing loudly turns a clap upgrade into a
/// test failure instead, since the `hooks` tests generate every shell's script.
fn patch(script: String, needle: &str, replacement: &str) -> String {
    assert!(
        script.contains(needle),
        "clap completion script no longer contains {needle:?}; \
         the patch in cli::completion_script needs updating for this clap version"
    );
    script.replace(needle, replacement)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PathOutput {
    Ordinary,
    Hook,
}

impl PathOutput {
    fn validate(self, path: &std::path::Path) -> Result<(), CliError> {
        if self == Self::Ordinary {
            return Ok(());
        }
        let text = path.to_str().ok_or(CliError::UnsafeHookPath)?;
        if !path.is_absolute() || text.contains(['\r', '\n', '\0']) {
            return Err(CliError::UnsafeHookPath);
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
#[test]
fn checked_path_rejects_invalid_native_bytes_before_display() {
    use std::os::unix::ffi::OsStrExt;
    let path = std::path::Path::new(std::ffi::OsStr::from_bytes(b"/bad\xff"));
    assert!(matches!(
        PathOutput::Hook.validate(path),
        Err(CliError::UnsafeHookPath)
    ));
}

// Consume the internal prefix outside clap so generated completions stay unchanged.
fn parse_and_run() -> Result<(), CliError> {
    let mut args: Vec<_> = std::env::args_os().collect();
    if !args.get(1).is_some_and(|arg| arg == "--hook-path") {
        return dispatch(Cli::parse_from(args), PathOutput::Ordinary);
    }
    args.remove(1);
    if args.iter().skip(1).any(|arg| arg.to_str().is_none()) {
        return Err(CliError::UnsafeHookPath);
    }
    // Clap normally prints help and version to stdout and exits successfully.
    // Only a selected path may do that in hook mode.
    let cli = Cli::try_parse_from(args).map_err(|_| CliError::InvalidHookCommand)?;
    dispatch(cli, PathOutput::Hook)
}

pub fn run() -> i32 {
    match parse_and_run() {
        Ok(()) => 0,
        Err(error) => {
            if !error.is_silent() {
                eprintln!("{error}");
            }
            match error {
                CliError::InvalidHookCommand => 2,
                CliError::UnsafeHookPath => 3,
                _ => 1,
            }
        }
    }
}

fn dispatch(cli: Cli, output: PathOutput) -> Result<(), CliError> {
    if output == PathOutput::Hook
        && !matches!(
            &cli.command,
            Commands::Resolve {
                list: false,
                json: false,
                ..
            } | Commands::Navigate { .. }
                | Commands::Complete {
                    command: complete::CompleteCommand::Recents {
                        json: false,
                        limit: None,
                        ..
                    } | complete::CompleteCommand::Frecents {
                        json: false,
                        limit: None,
                        ..
                    }
                }
                | Commands::Stack(stacks::StackCommandArgs {
                    command: Some(_),
                    list: false,
                    clear: false,
                    json: false,
                    ..
                })
        )
    {
        return Err(CliError::InvalidHookCommand);
    }
    match cli.command {
        Commands::Init {
            shell,
            command_not_found,
            menu,
            native_menu,
        } => init::run_init(shell, command_not_found, menu, native_menu),
        Commands::Resolve { query, list, json } => {
            with_config(|_, resolver| resolve::run_resolve(resolver, &query, list, json, output))
        }
        Commands::Complete { command } => {
            with_config(|_, resolver| complete::run_complete(resolver, command, output))
        }
        Commands::Navigate {
            mode,
            selector,
            session,
        } => complete::run_navigate(mode, selector.as_deref(), session.as_deref(), output),
        Commands::Bookmarks { json, command } => bookmarks::run_bookmarks(command, json),
        Commands::Stack(args) => stacks::run_stack(args, output),
        Commands::Menu(cmd) => {
            with_config(|config, resolver| menu::run_menu(&config.menu, resolver, cmd))
        }
    }
}

/// Loads the config once and hands the caller both it and a resolver built from
/// it, so a command that needs settings does not have to reach through the
/// resolver for them.
fn with_config(
    run: impl FnOnce(&AppConfig, &Resolver) -> Result<(), CliError>,
) -> Result<(), CliError> {
    let config = AppConfig::load()?;
    let resolver = Resolver::from_config(&config);
    run(&config, &resolver)
}
