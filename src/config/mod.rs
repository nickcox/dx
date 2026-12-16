//! Settings from `config.toml` and the environment. Every value follows one
//! precedence chain: flags, then environment, then file, then defaults.
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolveOptions {
    pub case_sensitive: bool,
}

impl Default for ResolveOptions {
    fn default() -> Self {
        Self {
            case_sensitive: true,
        }
    }
}

/// Interactive menu presentation. `item_max_len` of `None` disables truncation,
/// which `0` or a negative value selects from either source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSettings {
    pub item_max_len: Option<usize>,
    pub border: bool,
    pub max_rows: u16,
    pub max_results: usize,
    pub ls_colors: bool,
    /// Read by `dx init` and baked into the generated hook. Unlike the settings
    /// above these hold the *config-file* value only: `dx init` prefers the
    /// environment and treats a bad value here as a warning rather than a
    /// failure, so a broken config file cannot stop a shell profile loading.
    pub command_mappings: Option<String>,
    pub pwsh_key: Option<String>,
}

impl Default for MenuSettings {
    fn default() -> Self {
        Self {
            item_max_len: Some(80),
            border: false,
            max_rows: 20,
            max_results: 1000,
            ls_colors: false,
            command_mappings: None,
            pwsh_key: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppConfig {
    pub search_roots: Vec<PathBuf>,
    pub resolve: ResolveOptions,
    pub menu: MenuSettings,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("explicit config file does not exist: {0}")]
    MissingExplicit(PathBuf),
    #[error("failed to read config file {path}: {source}")]
    Read {
        path: String,
        source: std::io::Error,
    },
    #[error("failed to parse config file {path}: {source}")]
    Parse {
        path: String,
        source: toml::de::Error,
    },
}

#[derive(Debug, Deserialize, Default)]
struct TomlConfig {
    #[serde(default)]
    search_roots: Vec<String>,
    #[serde(default)]
    resolve: ResolveConfig,
    #[serde(default)]
    menu: MenuConfig,
}

#[derive(Debug, Deserialize, Default)]
struct ResolveConfig {
    case_sensitive: Option<bool>,
}

/// Numerics arrive as `i64` so an out-of-range or nonsensical value falls back
/// to the default exactly as it does from the environment, rather than the file
/// and the env var disagreeing about the same input.
#[derive(Debug, Deserialize, Default)]
struct MenuConfig {
    item_max_len: Option<i64>,
    border: Option<bool>,
    max_rows: Option<i64>,
    max_results: Option<i64>,
    ls_colors: Option<bool>,
    command_mappings: Option<String>,
    pwsh_key: Option<String>,
}

impl AppConfig {
    pub fn load() -> Result<Self, ConfigError> {
        Self::load_file().map(|base| merge_environment(base, |key| env::var_os(key)))
    }

    /// Hook generation needs file defaults without capturing live menu overrides.
    pub(crate) fn load_file() -> Result<Self, ConfigError> {
        let mut config = Self::default();
        if let Some((path, explicit)) = config_path_with_source() {
            match fs::read_to_string(&path) {
                Ok(raw) => {
                    let parsed = parse_toml(&raw, &path)?;
                    config = merge_toml(config, parsed);
                }
                Err(source) if source.kind() == std::io::ErrorKind::NotFound && explicit => {
                    return Err(ConfigError::MissingExplicit(path));
                }
                Err(source) if source.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => {
                    return Err(ConfigError::Read {
                        path: path.display().to_string(),
                        source,
                    });
                }
            }
        }

        Ok(config)
    }
}

pub fn config_path() -> Option<PathBuf> {
    config_path_with_source().map(|(path, _)| path)
}

fn config_path_with_source() -> Option<(PathBuf, bool)> {
    if let Some(path) = env::var_os("DX_CONFIG").filter(|value| !value.is_empty()) {
        return Some((PathBuf::from(path), true));
    }
    dirs::config_dir().map(|dir| (dir.join("dx").join("config.toml"), false))
}

fn parse_toml(raw: &str, path: &Path) -> Result<TomlConfig, ConfigError> {
    toml::from_str::<TomlConfig>(raw).map_err(|source| ConfigError::Parse {
        path: path.display().to_string(),
        source,
    })
}

fn merge_toml(mut base: AppConfig, parsed: TomlConfig) -> AppConfig {
    if !parsed.search_roots.is_empty() {
        base.search_roots = parsed
            .search_roots
            .into_iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
    }

    if let Some(case_sensitive) = parsed.resolve.case_sensitive {
        base.resolve.case_sensitive = case_sensitive;
    }

    if let Some(value) = parsed.menu.item_max_len {
        base.menu.item_max_len = menu_item_max_len(value);
    }
    if let Some(border) = parsed.menu.border {
        base.menu.border = border;
    }
    if let Some(value) = parsed.menu.max_rows {
        base.menu.max_rows = menu_max_rows(value, base.menu.max_rows);
    }
    if let Some(value) = parsed.menu.max_results {
        base.menu.max_results = menu_max_results(value, base.menu.max_results);
    }
    if let Some(ls_colors) = parsed.menu.ls_colors {
        base.menu.ls_colors = ls_colors;
    }
    // Deliberately not merged in `merge_environment`: `dx init` reads the
    // environment itself so it can keep failing loudly on a value the user just
    // typed while only warning about the file.
    if let Some(mappings) = parsed.menu.command_mappings {
        base.menu.command_mappings = Some(mappings);
    }
    if let Some(key) = parsed.menu.pwsh_key {
        base.menu.pwsh_key = Some(key);
    }

    base
}

/// `0` or negative disables truncation entirely.
fn menu_item_max_len(value: i64) -> Option<usize> {
    usize::try_from(value).ok().filter(|value| *value > 0)
}

fn menu_max_rows(value: i64, default: u16) -> u16 {
    u16::try_from(value)
        .ok()
        .filter(|value| *value > 0)
        .unwrap_or(default)
}

fn menu_max_results(value: i64, default: usize) -> usize {
    usize::try_from(value)
        .ok()
        .filter(|value| *value >= 1)
        .unwrap_or(default)
}

fn merge_environment(
    mut base: AppConfig,
    lookup: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> AppConfig {
    if let Some(raw) = lookup("DX_SEARCH_ROOTS") {
        let roots = env::split_paths(&raw)
            .filter(|path| !path.as_os_str().is_empty())
            .collect::<Vec<_>>();
        if !roots.is_empty() {
            base.search_roots = roots;
        }
    }

    let text = |key| lookup(key)?.into_string().ok();
    if let Some(raw) = text("DX_CASE_SENSITIVE") {
        base.resolve.case_sensitive = parse_bool(&raw, base.resolve.case_sensitive);
    }

    // An unparseable numeric now falls through to the config file rather than
    // jumping straight to the built-in default, which is the documented
    // precedence finally applying to these settings.
    let env_i64 = |key| text(key)?.trim().parse::<i64>().ok();
    if let Some(value) = env_i64("DX_MENU_ITEM_MAX_LEN") {
        base.menu.item_max_len = menu_item_max_len(value);
    }
    if let Some(value) = env_i64("DX_MENU_MAX_ROWS") {
        base.menu.max_rows = menu_max_rows(value, base.menu.max_rows);
    }
    if let Some(value) = env_i64("DX_MAX_MENU_RESULTS") {
        base.menu.max_results = menu_max_results(value, base.menu.max_results);
    }

    if let Some(raw) = text("DX_MENU_BORDER") {
        base.menu.border = parse_bool(&raw, base.menu.border);
    }
    if let Some(raw) = text("DX_MENU_LS_COLORS") {
        base.menu.ls_colors = parse_bool(&raw, base.menu.ls_colors);
    }

    base
}

/// The one truthiness rule for every `dx` boolean, from any source. An
/// unrecognised value keeps `default`, so it falls through to the next layer of
/// precedence rather than silently meaning "off".
pub(crate) fn parse_bool(input: &str, default: bool) -> bool {
    match input.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => true,
        "0" | "false" | "no" | "off" => false,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_toml_config() {
        let raw = r#"
search_roots = ["/tmp/work", "/tmp/play"]

[resolve]
case_sensitive = false
"#;
        let parsed = parse_toml(raw, Path::new("/tmp/test.toml")).expect("parse should succeed");
        let config = merge_toml(AppConfig::default(), parsed);

        assert_eq!(config.search_roots.len(), 2);
        assert!(!config.resolve.case_sensitive);
    }

    #[test]
    fn defaults_remain_when_toml_fields_missing() {
        let raw = r#"search_roots = []"#;
        let parsed = parse_toml(raw, Path::new("/tmp/test.toml")).expect("parse should succeed");
        let config = merge_toml(AppConfig::default(), parsed);

        assert!(config.search_roots.is_empty());
        assert!(config.resolve.case_sensitive);
    }

    #[test]
    fn environment_path_lists_use_platform_separator() {
        let raw = env::join_paths([Path::new("/a"), Path::new("/b"), Path::new("/c")])
            .expect("join paths");
        let roots = env::split_paths(&raw).collect::<Vec<_>>();
        assert_eq!(
            roots,
            vec![
                PathBuf::from("/a"),
                PathBuf::from("/b"),
                PathBuf::from("/c")
            ]
        );
    }

    fn load_with(body: &str, env: &[(&str, &str)]) -> AppConfig {
        let parsed = parse_toml(body, Path::new("dx.toml")).expect("parse config");
        merge_environment(merge_toml(AppConfig::default(), parsed), |key| {
            env.iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| (*value).into())
        })
    }

    #[test]
    fn menu_settings_default_when_nothing_configures_them() {
        let menu = load_with("", &[]).menu;
        assert_eq!(menu, MenuSettings::default());
        assert_eq!(menu.item_max_len, Some(80));
        assert_eq!(menu.max_rows, 20);
        assert_eq!(menu.max_results, 1000);
        assert!(!menu.border);
        assert!(!menu.ls_colors);
    }

    #[test]
    fn menu_settings_come_from_the_config_file() {
        let menu = load_with(
            "[menu]\nitem_max_len = 40\nborder = true\nmax_rows = 8\nmax_results = 25\nls_colors = true\n",
            &[],
        )
        .menu;

        assert_eq!(menu.item_max_len, Some(40));
        assert_eq!(menu.max_rows, 8);
        assert_eq!(menu.max_results, 25);
        assert!(menu.border);
        assert!(menu.ls_colors);
    }

    #[test]
    fn environment_overrides_the_config_file_for_every_menu_setting() {
        let file = "[menu]\nitem_max_len = 40\nborder = true\nmax_rows = 8\nmax_results = 25\nls_colors = true\n";
        let menu = load_with(
            file,
            &[
                ("DX_MENU_ITEM_MAX_LEN", "12"),
                ("DX_MENU_BORDER", "off"),
                ("DX_MENU_MAX_ROWS", "5"),
                ("DX_MAX_MENU_RESULTS", "7"),
                ("DX_MENU_LS_COLORS", "0"),
            ],
        )
        .menu;

        assert_eq!(menu.item_max_len, Some(12));
        assert_eq!(menu.max_rows, 5);
        assert_eq!(menu.max_results, 7);
        assert!(!menu.border);
        assert!(!menu.ls_colors);
    }

    #[test]
    fn environment_only_still_works_without_a_config_file() {
        let menu = load_with(
            "",
            &[
                ("DX_MENU_ITEM_MAX_LEN", "12"),
                ("DX_MENU_BORDER", "yes"),
                ("DX_MENU_MAX_ROWS", "5"),
                ("DX_MAX_MENU_RESULTS", "7"),
                ("DX_MENU_LS_COLORS", "1"),
            ],
        )
        .menu;

        assert_eq!(menu.item_max_len, Some(12));
        assert_eq!(menu.max_rows, 5);
        assert_eq!(menu.max_results, 7);
        assert!(menu.border);
        assert!(menu.ls_colors);
    }

    #[test]
    fn zero_or_negative_item_max_len_disables_truncation_from_either_source() {
        assert_eq!(
            load_with("[menu]\nitem_max_len = 0\n", &[])
                .menu
                .item_max_len,
            None
        );
        assert_eq!(
            load_with("[menu]\nitem_max_len = -3\n", &[])
                .menu
                .item_max_len,
            None
        );
        assert_eq!(
            load_with("", &[("DX_MENU_ITEM_MAX_LEN", "0")])
                .menu
                .item_max_len,
            None
        );
    }

    #[test]
    fn nonsense_numerics_fall_through_rather_than_taking_effect() {
        // An unparseable env value leaves the config-file value in place, which
        // is the documented precedence; previously it jumped to the default.
        let file = "[menu]\nmax_rows = 8\nmax_results = 25\nitem_max_len = 40\n";
        let menu = load_with(
            file,
            &[
                ("DX_MENU_MAX_ROWS", "not-a-number"),
                ("DX_MAX_MENU_RESULTS", ""),
                ("DX_MENU_ITEM_MAX_LEN", "   "),
            ],
        )
        .menu;

        assert_eq!(menu.max_rows, 8);
        assert_eq!(menu.max_results, 25);
        assert_eq!(menu.item_max_len, Some(40));

        // Out-of-range or non-positive values are rejected in favour of the default.
        assert_eq!(load_with("[menu]\nmax_rows = 0\n", &[]).menu.max_rows, 20);
        assert_eq!(
            load_with("[menu]\nmax_rows = 99999999\n", &[])
                .menu
                .max_rows,
            20
        );
        assert_eq!(
            load_with("[menu]\nmax_results = 0\n", &[]).menu.max_results,
            1000
        );
    }

    #[test]
    fn every_boolean_accepts_the_same_spellings() {
        for value in ["1", "true", "yes", "on", "TRUE", " on "] {
            assert!(
                load_with("", &[("DX_MENU_BORDER", value)]).menu.border,
                "border should be enabled by {value:?}"
            );
            assert!(
                load_with("", &[("DX_MENU_LS_COLORS", value)])
                    .menu
                    .ls_colors,
                "ls_colors should be enabled by {value:?}"
            );
        }

        let file = "[menu]\nborder = true\nls_colors = true\n";
        for value in ["0", "false", "no", "off"] {
            let menu = load_with(
                file,
                &[("DX_MENU_BORDER", value), ("DX_MENU_LS_COLORS", value)],
            )
            .menu;
            assert!(!menu.border, "border should be disabled by {value:?}");
            assert!(!menu.ls_colors, "ls_colors should be disabled by {value:?}");
        }
    }

    #[test]
    fn an_unrecognised_boolean_falls_through_to_the_config_file() {
        // `DX_MENU_LS_COLORS=banana` used to mean "off" and override the file.
        let file = "[menu]\nborder = true\nls_colors = true\n";
        let menu = load_with(
            file,
            &[
                ("DX_MENU_BORDER", "banana"),
                ("DX_MENU_LS_COLORS", "banana"),
            ],
        )
        .menu;

        assert!(menu.border);
        assert!(menu.ls_colors);
    }

    #[test]
    fn parse_bool_accepts_common_variants() {
        assert!(parse_bool("true", false));
        assert!(parse_bool("YES", false));
        assert!(!parse_bool("off", true));
        assert!(!parse_bool("0", true));
        assert!(parse_bool("invalid", true));
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn native_roots_survive_but_invalid_text_is_ignored() {
        use std::ffi::OsString;
        #[cfg(unix)]
        let invalid = <OsString as std::os::unix::ffi::OsStringExt>::from_vec(vec![0xff]);
        #[cfg(windows)]
        let invalid = <OsString as std::os::windows::ffi::OsStringExt>::from_wide(&[0xd800]);
        let base = load_with("[menu]\nborder=true\nmax_rows=8", &[]);
        let loaded = merge_environment(base, |_| Some(invalid.clone()));
        assert_eq!(loaded.search_roots, [PathBuf::from(invalid)]);
        assert!(loaded.menu.border);
        assert_eq!(loaded.menu.max_rows, 8);
    }
}
