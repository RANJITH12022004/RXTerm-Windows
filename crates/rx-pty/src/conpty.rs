//! Windows ConPTY source selection (bundled NuGet sideload vs system).
//!
//! Pin: `Microsoft.Windows.Console.ConPTY` **1.25.261218001** (MIT).
//! `portable-pty` 0.9 loads `conpty.dll` from the process search path when present,
//! otherwise uses `kernel32.dll`. We place the verified pair next to the executable
//! at build time and log which implementation will be used.

/// Pinned NuGet package id.
pub const CONPTY_PACKAGE_ID: &str = "Microsoft.Windows.Console.ConPTY";

/// Pinned NuGet package version (must match `third_party/conpty/manifest.json`).
pub const CONPTY_PACKAGE_VERSION: &str = "1.25.261218001";

/// Which ConPTY implementation `portable-pty` will prefer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConptySource {
    /// Sideloaded `conpty.dll` (+ `OpenConsole.exe`) next to the executable.
    Bundled,
    /// Inbox system ConPTY via `kernel32.dll`.
    System,
}

impl ConptySource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bundled => "bundled",
            Self::System => "system",
        }
    }
}

/// Detect whether a sideloaded `conpty.dll` sits next to the current executable.
///
/// On non-Windows hosts this always reports [`ConptySource::System`] (openpty).
pub fn detect_conpty_source() -> ConptySource {
    #[cfg(windows)]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let dll = dir.join("conpty.dll");
                let host = dir.join("OpenConsole.exe");
                if dll.is_file() && host.is_file() {
                    return ConptySource::Bundled;
                }
            }
        }
        ConptySource::System
    }
    #[cfg(not(windows))]
    {
        ConptySource::System
    }
}

/// Log a single line naming the ConPTY source in use (and the pin when bundled).
pub fn log_conpty_source() -> ConptySource {
    let source = detect_conpty_source();
    match source {
        ConptySource::Bundled => {
            eprintln!(
                "rx-pty: using bundled ConPTY ({CONPTY_PACKAGE_ID} {CONPTY_PACKAGE_VERSION}) via portable-pty sideload"
            );
        }
        ConptySource::System => {
            #[cfg(windows)]
            {
                eprintln!(
                    "rx-pty: using system ConPTY (kernel32); bundled {CONPTY_PACKAGE_ID} {CONPTY_PACKAGE_VERSION} not found next to executable"
                );
            }
            #[cfg(not(windows))]
            {
                // openpty path — keep quiet unless someone calls this on Unix intentionally.
            }
        }
    }
    source
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_matches_manifest_version_literal() {
        assert_eq!(CONPTY_PACKAGE_VERSION, "1.25.261218001");
        assert_eq!(CONPTY_PACKAGE_ID, "Microsoft.Windows.Console.ConPTY");
    }

    #[test]
    fn detect_returns_a_source() {
        let _ = detect_conpty_source();
    }
}
