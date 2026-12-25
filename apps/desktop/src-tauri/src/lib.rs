/// Crates wired for the workspace graph in M0; behaviour lands in later milestones.
fn core_crate_names() -> [&'static str; 8] {
    [
        rx_pty::crate_name(),
        rx_vt::crate_name(),
        rx_shellint::crate_name(),
        rx_record::crate_name(),
        rx_redact::crate_name(),
        rx_history::crate_name(),
        rx_export::crate_name(),
        rx_mcp::crate_name(),
    ]
}

/// Returns a short greeting used by the M0 smoke UI and unit tests.
#[tauri::command]
fn greet(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        "Hello from RXTerm V2".to_string()
    } else {
        format!("Hello, {trimmed}! RXTerm V2 is ready.")
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Keep workspace crates linked in release builds (M0 stubs).
    let _ = core_crate_names();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![greet])
        .run(tauri::generate_context!())
        .expect("error while running RXTerm");
}

#[cfg(test)]
mod tests {
    use super::{core_crate_names, greet};

    #[test]
    fn greet_empty_uses_default() {
        assert_eq!(greet(""), "Hello from RXTerm V2");
        assert_eq!(greet("   "), "Hello from RXTerm V2");
    }

    #[test]
    fn greet_includes_name() {
        let msg = greet("Ranjith");
        assert!(msg.contains("Ranjith"));
        assert!(msg.contains("RXTerm V2"));
    }

    #[test]
    fn workspace_crates_are_linked() {
        let names = core_crate_names();
        assert_eq!(names.len(), 8);
        assert!(names.iter().all(|name| name.starts_with("rx-")));
    }
}
