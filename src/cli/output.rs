use super::CliError;
use std::io::{self, Write};

// Keep delivery errors separate from the public command error enum.
#[derive(Debug)]
pub(super) enum Failure {
    Command(CliError),
    Stdout(io::Error),
}

impl<E: Into<CliError>> From<E> for Failure {
    fn from(error: E) -> Self {
        Self::Command(error.into())
    }
}

pub(super) type CommandResult = Result<(), Failure>;

pub(super) fn emit(write: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> CommandResult {
    write_output(&mut io::stdout().lock(), write)
}

fn write_output(
    out: &mut dyn Write,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> CommandResult {
    write(out)
        .and_then(|()| out.flush())
        .map_err(Failure::Stdout)
}

pub(super) fn line(value: impl std::fmt::Display) -> CommandResult {
    emit(|out| writeln!(out, "{value}"))
}

pub(super) fn text(value: &str) -> CommandResult {
    emit(|out| out.write_all(value.as_bytes()))
}

pub(super) fn diagnostic(message: std::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}

pub(super) fn finish(result: CommandResult, err: &mut dyn Write) -> i32 {
    match result {
        Ok(()) => 0,
        Err(Failure::Stdout(error)) => {
            if error.kind() != io::ErrorKind::BrokenPipe {
                let _ = writeln!(err, "dx: failed to write stdout: {error}");
            }
            1
        }
        Err(Failure::Command(error)) => {
            if !error.is_silent() {
                let _ = writeln!(err, "{error}");
            }
            match error {
                CliError::InvalidHookCommand => 2,
                CliError::UnsafeHookPath => 3,
                _ => 1,
            }
        }
    }
}

#[cfg(test)]
mod tests;
