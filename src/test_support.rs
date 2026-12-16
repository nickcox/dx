pub use tempfile::TempDir;

pub fn temp_dir(label: &str) -> TempDir {
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    builder
        .prefix(&format!("dx-{label}-"))
        .tempdir()
        .expect("create temporary directory")
}
