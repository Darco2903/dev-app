use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[cfg(windows)]
const EXE_NAME: &str = "cloudflared.exe";
#[cfg(not(windows))]
const EXE_NAME: &str = "cloudflared";

/// Folders cloudflared is usually installed in, besides `PATH`.
/// Apps opened from Finder on macOS don't get the shell's `PATH`, hence Homebrew's folders.
fn known_locations() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    let dirs = vec![PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")];

    #[cfg(target_os = "linux")]
    let dirs = {
        let mut dirs = vec![PathBuf::from("/usr/local/bin"), PathBuf::from("/usr/bin")];
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join(".local/bin"));
        }
        dirs
    };

    #[cfg(windows)]
    let dirs = ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(|var| std::env::var_os(var))
        .map(|dir| PathBuf::from(dir).join("cloudflared"))
        .collect();

    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    let dirs = Vec::new();

    dirs
}

/// The configured path wins (and must exist); otherwise `PATH`, then the known folders.
pub fn find_cloudflared(configured: Option<&str>) -> Option<PathBuf> {
    let configured = configured.map(str::trim).filter(|p| !p.is_empty()).map(Path::new);
    find_in(configured, std::env::var_os("PATH").as_deref(), &known_locations())
}

fn find_in(configured: Option<&Path>, path_var: Option<&OsStr>, known: &[PathBuf]) -> Option<PathBuf> {
    if let Some(path) = configured {
        return path.is_file().then(|| path.to_path_buf());
    }

    let on_path = path_var.into_iter().flat_map(std::env::split_paths);
    on_path
        .chain(known.iter().cloned())
        .map(|dir| dir.join(EXE_NAME))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fake_exe(dir: &Path) -> PathBuf {
        let path = dir.join(EXE_NAME);
        fs::write(&path, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    fn path_var(dirs: &[&Path]) -> std::ffi::OsString {
        std::env::join_paths(dirs).unwrap()
    }

    #[test]
    fn configured_path_wins() {
        let configured = tempfile::tempdir().unwrap();
        let on_path = tempfile::tempdir().unwrap();
        let exe = fake_exe(configured.path());
        fake_exe(on_path.path());
        let found = find_in(Some(&exe), Some(&path_var(&[on_path.path()])), &[]);
        assert_eq!(found, Some(exe));
    }

    #[test]
    fn missing_configured_path_does_not_fall_back() {
        let on_path = tempfile::tempdir().unwrap();
        fake_exe(on_path.path());
        let missing = on_path.path().join("nope").join(EXE_NAME);
        assert_eq!(find_in(Some(&missing), Some(&path_var(&[on_path.path()])), &[]), None);
    }

    #[test]
    fn found_on_path() {
        let empty = tempfile::tempdir().unwrap();
        let on_path = tempfile::tempdir().unwrap();
        let exe = fake_exe(on_path.path());
        let found = find_in(None, Some(&path_var(&[empty.path(), on_path.path()])), &[]);
        assert_eq!(found, Some(exe));
    }

    #[test]
    fn found_in_known_location() {
        let empty = tempfile::tempdir().unwrap();
        let known = tempfile::tempdir().unwrap();
        let exe = fake_exe(known.path());
        let found = find_in(None, Some(&path_var(&[empty.path()])), &[known.path().to_path_buf()]);
        assert_eq!(found, Some(exe));
    }

    #[test]
    fn not_found_anywhere() {
        let empty = tempfile::tempdir().unwrap();
        let found = find_in(None, Some(&path_var(&[empty.path()])), &[empty.path().to_path_buf()]);
        assert_eq!(found, None);
    }

    #[test]
    fn empty_configured_path_is_auto_detect() {
        assert_eq!(find_cloudflared(Some("  ")), find_cloudflared(None));
    }
}
