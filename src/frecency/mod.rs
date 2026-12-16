//! Reads zoxide's database, when present, to rank directories by frequency and
//! recency. Absent zoxide, lookups return nothing rather than failing.
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// Whether the generated hooks should install `z` and `cdf`.
///
/// Checked when `dx init` builds the hook rather than when the commands run, so
/// that a shell without zoxide simply does not get them. Wrappers that silently
/// find nothing are worse than a missing command, and defining `z` regardless
/// would shadow an existing one from zsh-z or rupa/z with a version that cannot
/// work.
///
/// `DX_FRECENCY` overrides the detection either way. Detection reads `PATH`
/// directly instead of running `zoxide --version`: `dx init` is evaluated by
/// every new shell, so this must not cost a process spawn.
pub fn frecency_commands_available() -> bool {
    match std::env::var("DX_FRECENCY") {
        Ok(value) if !value.trim().is_empty() => {
            crate::config::parse_bool(&value, zoxide_on_path())
        }
        _ => zoxide_on_path(),
    }
}

fn zoxide_on_path() -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };

    std::env::split_paths(&path).any(|dir| {
        if dir.as_os_str().is_empty() {
            return false;
        }
        executable_exists(&dir.join(ZOXIDE_BINARY))
    })
}

#[cfg(unix)]
fn executable_exists(candidate: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    candidate
        .metadata()
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn executable_exists(candidate: &std::path::Path) -> bool {
    // Windows carries the executable bit in the extension instead.
    [".exe", ".cmd", ".bat", ""].iter().any(|extension| {
        candidate
            .with_extension(extension.trim_start_matches('.'))
            .is_file()
    })
}

const ZOXIDE_BINARY: &str = "zoxide";

pub trait FrecencyProvider {
    fn query(&self, filter: &str) -> Vec<PathBuf>;
    fn is_available(&self) -> bool;
}

#[derive(Debug)]
pub struct ZoxideProvider {
    binary: String,
    available: OnceLock<bool>,
}

impl ZoxideProvider {
    pub fn new() -> Self {
        Self {
            binary: "zoxide".to_string(),
            available: OnceLock::new(),
        }
    }

    #[cfg(test)]
    fn with_binary(binary: &str) -> Self {
        Self {
            binary: binary.to_string(),
            available: OnceLock::new(),
        }
    }

    /// A list cannot distinguish embedded newlines from record boundaries.
    pub(crate) fn query_one(&self, filter: &str) -> Result<Option<PathBuf>, std::str::Utf8Error> {
        if !self.is_available() {
            return Ok(None);
        }
        let mut command = Command::new(&self.binary);
        command.args(["query", "--"]);
        let filter = filter.trim();
        if !filter.is_empty() {
            command.arg(filter);
        }
        let Ok(output) = command.output() else {
            return Ok(None);
        };
        if !output.status.success() || output.stdout.is_empty() {
            return Ok(None);
        }
        let record = std::str::from_utf8(&output.stdout)?;
        Ok(Some(PathBuf::from(
            record.strip_suffix('\n').unwrap_or(record),
        )))
    }

    fn detect_availability(&self) -> bool {
        Command::new(&self.binary)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }
}

impl Default for ZoxideProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FrecencyProvider for ZoxideProvider {
    fn query(&self, filter: &str) -> Vec<PathBuf> {
        if !self.is_available() {
            return Vec::new();
        }

        let mut command = Command::new(&self.binary);
        command.arg("query").arg("--list");

        let trimmed = filter.trim();
        if !trimmed.is_empty() {
            command.arg(trimmed);
        }

        let output = match command.output() {
            Ok(value) => value,
            Err(_) => return Vec::new(),
        };

        if !output.status.success() {
            return Vec::new();
        }

        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect()
    }

    fn is_available(&self) -> bool {
        *self.available.get_or_init(|| self.detect_availability())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{FrecencyProvider, ZoxideProvider};

    #[derive(Debug)]
    struct MockProvider {
        available: bool,
        values: Vec<PathBuf>,
    }

    impl FrecencyProvider for MockProvider {
        fn query(&self, _filter: &str) -> Vec<PathBuf> {
            self.values.clone()
        }

        fn is_available(&self) -> bool {
            self.available
        }
    }

    #[test]
    fn unavailable_zoxide_provider_reports_false() {
        let temp = crate::test_support::temp_dir("missing-zoxide");
        let provider = ZoxideProvider::with_binary(temp.path().join("zoxide").to_str().unwrap());
        assert!(!provider.is_available());
    }

    #[test]
    fn unavailable_zoxide_provider_returns_empty_query_results() {
        let temp = crate::test_support::temp_dir("missing-zoxide");
        let provider = ZoxideProvider::with_binary(temp.path().join("zoxide").to_str().unwrap());
        assert!(provider.query("proj").is_empty());
    }

    #[test]
    fn frecency_provider_trait_contract_can_be_mocked() {
        let provider = MockProvider {
            available: true,
            values: vec![PathBuf::from("/a"), PathBuf::from("/b")],
        };

        assert!(provider.is_available());
        assert_eq!(
            provider.query("anything"),
            vec![PathBuf::from("/a"), PathBuf::from("/b")]
        );
    }
}
