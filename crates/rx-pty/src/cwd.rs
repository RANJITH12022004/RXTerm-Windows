//! Working-directory validation and home fallback (spec §3.2 / §3.7).

use std::path::{Path, PathBuf};

use crate::error::PtyError;

/// Result of resolving a spawn cwd.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCwd {
    pub path: PathBuf,
    /// True when the requested cwd was missing/invalid and home was used.
    pub fell_back_to_home: bool,
    pub warning: Option<String>,
}

/// Resolve `requested` to an existing directory, else the user home directory.
pub fn resolve_cwd(requested: Option<&Path>) -> Result<ResolvedCwd, PtyError> {
    resolve_cwd_with_home(requested, dirs_home())
}

fn dirs_home() -> Option<PathBuf> {
    env_home().or_else(legacy_home)
}

fn env_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn legacy_home() -> Option<PathBuf> {
    // Minimal fallback without an extra crate: expand ~ is not needed here.
    None
}

/// Testable resolver with an injected home directory.
pub fn resolve_cwd_with_home(
    requested: Option<&Path>,
    home: Option<PathBuf>,
) -> Result<ResolvedCwd, PtyError> {
    if let Some(path) = requested {
        if path.is_dir() {
            return Ok(ResolvedCwd {
                path: path.to_path_buf(),
                fell_back_to_home: false,
                warning: None,
            });
        }
        let home = home.ok_or_else(|| PtyError::BadCwd {
            path: path.display().to_string(),
        })?;
        if !home.is_dir() {
            return Err(PtyError::BadCwd {
                path: home.display().to_string(),
            });
        }
        return Ok(ResolvedCwd {
            path: home,
            fell_back_to_home: true,
            warning: Some(format!(
                "cwd '{}' is missing or not a directory; using home",
                path.display()
            )),
        });
    }

    let home = home.ok_or_else(|| PtyError::BadCwd {
        path: "(home)".into(),
    })?;
    if !home.is_dir() {
        return Err(PtyError::BadCwd {
            path: home.display().to_string(),
        });
    }
    Ok(ResolvedCwd {
        path: home,
        fell_back_to_home: false,
        warning: None,
    })
}

#[cfg(test)]
mod tests {
    use super::resolve_cwd_with_home;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("rx-pty-cwd-{label}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn uses_requested_when_directory_exists() {
        let dir = temp_dir("ok");
        let resolved = resolve_cwd_with_home(Some(&dir), Some(temp_dir("home"))).unwrap();
        assert_eq!(resolved.path, dir);
        assert!(!resolved.fell_back_to_home);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn falls_back_to_home_when_missing() {
        let home = temp_dir("home");
        let missing = home.join("does-not-exist");
        let resolved = resolve_cwd_with_home(Some(&missing), Some(home.clone())).unwrap();
        assert_eq!(resolved.path, home);
        assert!(resolved.fell_back_to_home);
        assert!(resolved.warning.is_some());
        let _ = fs::remove_dir_all(home);
    }
}
