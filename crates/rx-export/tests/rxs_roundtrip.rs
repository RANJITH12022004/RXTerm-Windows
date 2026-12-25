//! RXS export golden checks: JSON against spec/rxs-1.schema.json (via
//! scripts/validate-rxs-file.mjs + ajv), Markdown/JSON consistency, secret
//! placeholder checks, and asciicast v3 shape.
//!
//! These validate the golden files in fixtures/export today. When rx-export
//! implements writers (M4), generate exports from the same session, compare
//! with these goldens (UPDATE_GOLDENS=1 to refresh) and re-run the checks:
//!   cargo test -p rx-export --features qa-export-api --test rxs_roundtrip

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn export_dir() -> PathBuf {
    root().join("fixtures/export")
}

fn read(name: &str) -> String {
    let p = export_dir().join(name);
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()))
}

/// Validate a JSON file with ajv. Returns None if node/ajv are unavailable.
fn schema_validate(path: &Path) -> Option<Result<(), String>> {
    let script = root().join("scripts/validate-rxs-file.mjs");
    let out = Command::new("node")
        .arg(&script)
        .arg(path)
        .current_dir(root())
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if stderr.contains("ajv is required") || stderr.contains("Cannot find module") {
        return None;
    }
    Some(if out.status.success() {
        Ok(())
    } else {
        Err(stderr)
    })
}

#[test]
fn golden_json_validates_against_schema() {
    match schema_validate(&export_dir().join("bug_capture.rxs.json")) {
        Some(Ok(())) => {}
        Some(Err(e)) => panic!("schema validation failed: {e}"),
        None => eprintln!("skipped: node/ajv not installed (run npm ci in apps/desktop)"),
    }
    // The checked-in spec sample must keep validating too.
    if let Some(Err(e)) = schema_validate(&root().join("spec/examples/sample.rxs.json")) {
        panic!("sample validation failed: {e}");
    }
}

#[test]
fn schema_rejects_invalid_export() {
    let bad = std::env::temp_dir().join("rxterm-qa-invalid.rxs.json");
    fs::write(
        &bad,
        r#"{"schema":"rxs","version":"2.0","kind":"nope","commands":[{"seq":0}]}"#,
    )
    .unwrap();
    if let Some(result) = schema_validate(&bad) {
        assert!(
            result.is_err(),
            "invalid export must fail schema validation"
        );
    }
    let _ = fs::remove_file(&bad);
}

#[test]
fn golden_json_round_trips_through_serde() {
    let text = read("bug_capture.rxs.json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("parse golden json");
    let again: serde_json::Value =
        serde_json::from_str(&serde_json::to_string_pretty(&v).unwrap()).unwrap();
    assert_eq!(v, again);
    assert_eq!(v["schema"], "rxs");
    let cmds = v["commands"].as_array().unwrap();
    for (i, c) in cmds.iter().enumerate() {
        assert_eq!(
            c["seq"].as_u64().unwrap() as usize,
            i + 1,
            "seq must be 1-based and ordered"
        );
    }
}

#[test]
fn markdown_and_json_describe_the_same_commands() {
    let v: serde_json::Value = serde_json::from_str(&read("bug_capture.rxs.json")).unwrap();
    let md = read("bug_capture.rxs.md");
    for c in v["commands"].as_array().unwrap() {
        let seq = c["seq"].as_u64().unwrap();
        let cmd = c["command"].as_str().unwrap();
        let heading = format!("### [{seq}] ");
        let line = md.lines().find(|l| l.starts_with(&heading));
        let line = line.unwrap_or_else(|| panic!("markdown missing heading {heading}"));
        assert!(
            line.contains(cmd),
            "heading {line:?} does not contain command {cmd:?}"
        );
        if let Some(code) = c["exit_code"].as_i64() {
            assert!(
                line.contains(&format!("exit {code}")),
                "heading {line:?} missing exit {code}"
            );
        }
    }
}

#[test]
fn goldens_contain_no_raw_secrets_or_escape_codes() {
    for name in ["bug_capture.rxs.json", "bug_capture.rxs.md"] {
        let text = read(name);
        assert!(!text.contains('\u{1b}'), "{name} contains ESC");
        // Fake token shapes that must never survive redaction.
        for pat in ["ghp_", "AKIA", "sk-", "-----BEGIN"] {
            assert!(!text.contains(pat), "{name} contains secret-like {pat}");
        }
    }
    let json: serde_json::Value = serde_json::from_str(&read("bug_capture.rxs.json")).unwrap();
    if json["redaction"]["applied"].as_bool() == Some(true) {
        assert!(read("bug_capture.rxs.md").contains("[REDACTED:"));
    }
}

/// Minimal asciicast v3 shape check (https://docs.asciinema.org/manual/asciicast/v3/).
fn check_asciicast_v3(text: &str) -> Result<usize, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    let header: serde_json::Value = serde_json::from_str(lines.next().ok_or("empty cast")?)
        .map_err(|e| format!("header: {e}"))?;
    if header["version"].as_i64() != Some(3) {
        return Err(format!(
            "header version must be 3, got {}",
            header["version"]
        ));
    }
    let cols = header["term"]["cols"].as_u64().ok_or("term.cols missing")?;
    let rows = header["term"]["rows"].as_u64().ok_or("term.rows missing")?;
    if cols == 0 || rows == 0 {
        return Err("term size must be positive".into());
    }
    let mut events = 0;
    for (n, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let ev: serde_json::Value =
            serde_json::from_str(line).map_err(|e| format!("event line {}: {e}", n + 2))?;
        let arr = ev.as_array().ok_or("event must be an array")?;
        if arr.len() != 3 {
            return Err(format!("event line {} must have 3 elements", n + 2));
        }
        let interval = arr[0].as_f64().ok_or("interval must be a number")?;
        if interval < 0.0 {
            return Err("interval must be >= 0 (v3 uses relative intervals)".into());
        }
        let code = arr[1].as_str().ok_or("code must be a string")?;
        let data = arr[2].as_str().ok_or("data must be a string")?;
        match code {
            "o" | "i" | "m" | "x" => {}
            "r" => {
                let ok = data
                    .split_once('x')
                    .map(|(c, r)| c.parse::<u16>().is_ok() && r.parse::<u16>().is_ok())
                    .unwrap_or(false);
                if !ok {
                    return Err(format!("resize data must be COLSxROWS, got {data:?}"));
                }
            }
            _ => {} // unknown codes must be ignored
        }
        events += 1;
    }
    Ok(events)
}

#[test]
fn golden_cast_has_asciicast_v3_shape() {
    let n = check_asciicast_v3(&read("bug_capture.cast")).expect("v3 shape");
    assert!(n >= 3);
}

#[test]
fn asciicast_v2_header_is_rejected_as_v3() {
    let v2 = "{\"version\": 2, \"width\": 80, \"height\": 24}\n[0.5, \"o\", \"hi\"]\n";
    assert!(check_asciicast_v3(v2).is_err());
    let bad_resize =
        "{\"version\": 3, \"term\": {\"cols\": 80, \"rows\": 24}}\n[0.5, \"r\", \"80\"]\n";
    assert!(check_asciicast_v3(bad_resize).is_err());
}

#[test]
#[ignore = "rx-export writers not implemented on v2 (M4); enable qa-export-api to round-trip generated exports against these goldens"]
fn product_export_roundtrip_pending() {}
