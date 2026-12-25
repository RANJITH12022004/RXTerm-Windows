//! Loader and golden-compare helper for fixtures/vt.
//!
//! Layout (see fixtures/vt/README.md):
//! - <name>.in         raw input bytes (binary safe)
//! - <name>.case.json  case metadata: size, chunking, resizes, description
//! - <name>.grid.json  golden GridSnapshot
//!
//! UPDATE_GOLDENS=1 rewrites <name>.grid.json from the model under test.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::vtref::GridSnapshot;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResizeAt {
    /// Apply the resize before feeding the byte at this offset.
    pub at_offset: usize,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaseMeta {
    pub description: String,
    pub cols: u16,
    pub rows: u16,
    /// Feed the input in chunks of these sizes (cycled). Empty = one write.
    #[serde(default)]
    pub chunks: Vec<usize>,
    /// Also check that feeding one byte at a time gives the same snapshot.
    #[serde(default = "default_true")]
    pub check_byte_by_byte: bool,
    #[serde(default)]
    pub resizes: Vec<ResizeAt>,
    /// Known limitation marker (m1-spec 11.2). Reported, not silently skipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub known_issue: Option<String>,
}

fn default_true() -> bool {
    true
}

pub struct Fixture {
    pub name: String,
    pub input: Vec<u8>,
    pub meta: CaseMeta,
    pub golden_path: PathBuf,
}

pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vt")
}

pub fn load_all() -> Vec<Fixture> {
    let dir = fixtures_dir();
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_suffix(".case.json").map(str::to_string)
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let input = fs::read(dir.join(format!("{name}.in"))).expect("read .in");
            let meta: CaseMeta = serde_json::from_slice(
                &fs::read(dir.join(format!("{name}.case.json"))).expect("read .case.json"),
            )
            .unwrap_or_else(|e| panic!("parse {name}.case.json: {e}"));
            Fixture {
                golden_path: dir.join(format!("{name}.grid.json")),
                name,
                input,
                meta,
            }
        })
        .collect()
}

pub fn update_goldens() -> bool {
    std::env::var("UPDATE_GOLDENS")
        .map(|v| v == "1")
        .unwrap_or(false)
}

pub fn read_golden(path: &Path) -> Option<GridSnapshot> {
    let bytes = fs::read(path).ok()?;
    Some(serde_json::from_slice(&bytes).unwrap_or_else(|e| panic!("parse {}: {e}", path.display())))
}

pub fn write_golden(path: &Path, snap: &GridSnapshot) {
    let mut s = serde_json::to_string_pretty(snap).expect("serialize golden");
    s.push('\n');
    fs::write(path, s).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

/// Human-readable diff between golden and actual snapshots.
pub fn diff(expected: &GridSnapshot, actual: &GridSnapshot) -> String {
    let mut out = String::new();
    if (expected.cols, expected.rows) != (actual.cols, actual.rows) {
        out.push_str(&format!(
            "size: expected {}x{}, actual {}x{}\n",
            expected.cols, expected.rows, actual.cols, actual.rows
        ));
    }
    let rows = expected.lines.len().max(actual.lines.len());
    out.push_str("  row | expected | actual\n");
    for r in 0..rows {
        let e = expected.lines.get(r).map(String::as_str).unwrap_or("");
        let a = actual.lines.get(r).map(String::as_str).unwrap_or("");
        let mark = if e == a { " " } else { "!" };
        out.push_str(&format!("{mark} {r:4} | {e:?} | {a:?}\n"));
    }
    if expected.cursor != actual.cursor {
        out.push_str(&format!(
            "cursor: expected {:?}, actual {:?}\n",
            expected.cursor, actual.cursor
        ));
    }
    if expected.modes != actual.modes {
        out.push_str(&format!(
            "modes: expected {:?}, actual {:?}\n",
            expected.modes, actual.modes
        ));
    }
    if expected.attrs != actual.attrs {
        out.push_str(&format!(
            "attrs:\n  expected {:#?}\n  actual   {:#?}\n",
            expected.attrs, actual.attrs
        ));
    }
    if expected.title != actual.title {
        out.push_str(&format!(
            "title: expected {:?}, actual {:?}\n",
            expected.title, actual.title
        ));
    }
    if expected.osc_events != actual.osc_events {
        out.push_str(&format!(
            "osc_events:\n  expected {:#?}\n  actual   {:#?}\n",
            expected.osc_events, actual.osc_events
        ));
    }
    if expected.replies_hex != actual.replies_hex {
        out.push_str(&format!(
            "replies: expected {}, actual {}\n",
            expected.replies_hex, actual.replies_hex
        ));
    }
    out
}

/// Compare with golden, or rewrite it when UPDATE_GOLDENS=1.
pub fn check_golden(name: &str, path: &Path, actual: &GridSnapshot) {
    if update_goldens() {
        write_golden(path, actual);
        return;
    }
    let Some(expected) = read_golden(path) else {
        panic!(
            "{name}: missing golden {}; run UPDATE_GOLDENS=1 cargo test -p rx-vt --test vt_fixtures",
            path.display()
        );
    };
    if expected != *actual {
        panic!(
            "{name}: screen state differs from golden\n{}",
            diff(&expected, actual)
        );
    }
}
