//! Environment construction for spawned shells (spec §3.7).

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;

/// Keys that mislead child programs when inherited from another terminal host.
const STRIP_KEYS: &[&str] = &[
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "TERMINAL_EMULATOR",
    "WT_SESSION",
    "WT_PROFILE_ID",
    "ITERM_SESSION_ID",
    "KONSOLE_VERSION",
    "GNOME_TERMINAL_SERVICE",
    "VTE_VERSION",
    "ALACRITTY_SOCKET",
    "KITTY_WINDOW_ID",
    "WEZTERM_PANE",
    "ELECTRON_RUN_AS_NODE",
    "ELECTRON_NO_ASAR",
];

/// Inputs for building a child environment.
#[derive(Debug, Clone, Default)]
pub struct EnvBuilder {
    pub term: String,
    pub app_version: String,
    pub session_id: String,
    /// Profile `env` overrides applied last.
    pub overrides: BTreeMap<String, String>,
}

impl EnvBuilder {
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            term: "xterm-256color".into(),
            app_version: env!("CARGO_PKG_VERSION").into(),
            session_id: session_id.into(),
            overrides: BTreeMap::new(),
        }
    }

    pub fn with_term(mut self, term: impl Into<String>) -> Self {
        self.term = term.into();
        self
    }

    pub fn with_overrides(mut self, overrides: BTreeMap<String, String>) -> Self {
        self.overrides = overrides;
        self
    }

    /// Build env map from the current process environment plus RXTerm defaults.
    pub fn build(&self) -> BTreeMap<String, String> {
        self.build_from(env::vars_os())
    }

    /// Testable builder from an arbitrary inherited env.
    pub fn build_from<I, K, V>(&self, inherited: I) -> BTreeMap<String, String>
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<OsString>,
        V: Into<OsString>,
    {
        let mut map = BTreeMap::new();
        for (k, v) in inherited {
            let key = k.into().to_string_lossy().into_owned();
            let val = v.into().to_string_lossy().into_owned();
            if STRIP_KEYS.iter().any(|s| s.eq_ignore_ascii_case(&key)) {
                continue;
            }
            map.insert(key, val);
        }

        map.insert("TERM".into(), self.term.clone());
        map.insert("COLORTERM".into(), "truecolor".into());
        map.insert("TERM_PROGRAM".into(), "RXTerm".into());
        map.insert("TERM_PROGRAM_VERSION".into(), self.app_version.clone());
        map.insert("RXTERM_SESSION_ID".into(), self.session_id.clone());

        #[cfg(unix)]
        ensure_utf8_locale(&mut map);

        for (k, v) in &self.overrides {
            map.insert(k.clone(), v.clone());
        }

        map
    }
}

#[cfg(unix)]
fn ensure_utf8_locale(map: &mut BTreeMap<String, String>) {
    let has_lang = map.get("LANG").map(|v| !v.is_empty()).unwrap_or(false);
    let has_lc = map.get("LC_CTYPE").map(|v| !v.is_empty()).unwrap_or(false);
    if has_lang || has_lc {
        return;
    }
    // Prefer C.UTF-8 on Linux; en_US.UTF-8 on macOS (spec §3.7).
    #[cfg(target_os = "macos")]
    let fallback = "en_US.UTF-8";
    #[cfg(not(target_os = "macos"))]
    let fallback = "C.UTF-8";
    map.insert("LANG".into(), fallback.into());
    map.insert("LC_CTYPE".into(), fallback.into());
}

#[cfg(test)]
mod tests {
    use super::{EnvBuilder, STRIP_KEYS};
    use std::collections::BTreeMap;

    #[test]
    fn strips_foreign_term_program_and_sets_rxterm() {
        let inherited: [(String, String); 4] = [
            ("PATH".into(), "/usr/bin".into()),
            ("TERM_PROGRAM".into(), "iTerm.app".into()),
            ("TERM_PROGRAM_VERSION".into(), "3.0".into()),
            ("WT_SESSION".into(), "abc".into()),
        ];
        let env = EnvBuilder::new("sess-1")
            .with_term("xterm-256color")
            .build_from(inherited);
        assert_eq!(env.get("TERM_PROGRAM").map(String::as_str), Some("RXTerm"));
        assert_eq!(
            env.get("RXTERM_SESSION_ID").map(String::as_str),
            Some("sess-1")
        );
        assert_eq!(env.get("COLORTERM").map(String::as_str), Some("truecolor"));
        assert_eq!(env.get("TERM").map(String::as_str), Some("xterm-256color"));
        assert!(!env.contains_key("WT_SESSION"));
        for key in STRIP_KEYS {
            if *key == "TERM_PROGRAM" || *key == "TERM_PROGRAM_VERSION" {
                continue;
            }
            assert!(!env.contains_key(*key), "stripped key still present: {key}");
        }
    }

    #[test]
    fn profile_overrides_win() {
        let mut overrides = BTreeMap::new();
        overrides.insert("FOO".into(), "bar".into());
        overrides.insert("TERM".into(), "rxterm-test".into());
        let env = EnvBuilder::new("s")
            .with_overrides(overrides)
            .build_from(Vec::<(String, String)>::new());
        assert_eq!(env.get("FOO").map(String::as_str), Some("bar"));
        assert_eq!(env.get("TERM").map(String::as_str), Some("rxterm-test"));
    }
}
