use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::{Listener, Manager};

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

/// Event name the frontend emits after mount + first paint (`requestAnimationFrame`).
pub const CI_FRONTEND_READY_EVENT: &str = "ci-frontend-ready";

fn write_ci_ready_signal() {
    if let Ok(path) = std::env::var("RXTERM_CI_READY_FILE") {
        if let Some(parent) = std::path::Path::new(&path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(err) = std::fs::write(&path, b"ready\n") {
            eprintln!("RXTERM_CI_READY_FILE write failed: {err}");
        } else {
            eprintln!("RXTerm ready signal written to {path} (window shown + frontend paint)");
        }
    }
}

/// Write the CI ready file only once both gates have passed.
fn maybe_write_ci_ready(window_shown: &AtomicBool, frontend_painted: &AtomicBool) {
    if window_shown.load(Ordering::SeqCst) && frontend_painted.load(Ordering::SeqCst) {
        write_ci_ready_signal();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Keep workspace crates linked in release builds (M0 stubs).
    let _ = core_crate_names();

    let window_shown = Arc::new(AtomicBool::new(false));
    let frontend_painted = Arc::new(AtomicBool::new(false));

    let window_shown_for_event = Arc::clone(&window_shown);
    let frontend_painted_for_event = Arc::clone(&frontend_painted);
    let window_shown_for_listen = Arc::clone(&window_shown);
    let frontend_painted_for_listen = Arc::clone(&frontend_painted);

    tauri::Builder::default()
        .setup(move |app| {
            // Do **not** write the ready file here — setup can succeed before the
            // window is visible or the webview has painted. A crash in between
            // would still leave a ready file and falsely pass CI smoke.

            let handle = app.handle().clone();
            let _ = app.listen(CI_FRONTEND_READY_EVENT, move |_| {
                frontend_painted_for_listen.store(true, Ordering::SeqCst);
                // Frontend paint implies the webview is up; still require the
                // main window to have been shown (or at least created+visible).
                if handle.get_webview_window("main").is_some() {
                    window_shown_for_listen.store(true, Ordering::SeqCst);
                }
                maybe_write_ci_ready(&window_shown_for_listen, &frontend_painted_for_listen);
            });

            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() != "main" {
                return;
            }
            // Treat focus / resize / scale as evidence the main window is on screen
            // (including Minimized launches used by Windows CI smoke).
            match event {
                tauri::WindowEvent::Focused(_)
                | tauri::WindowEvent::Resized(_)
                | tauri::WindowEvent::ScaleFactorChanged { .. } => {
                    window_shown_for_event.store(true, Ordering::SeqCst);
                    maybe_write_ci_ready(&window_shown_for_event, &frontend_painted_for_event);
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![greet])
        .run(tauri::generate_context!())
        .expect("error while running RXTerm");
}

#[cfg(test)]
mod tests {
    use super::{core_crate_names, greet, CI_FRONTEND_READY_EVENT};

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

    #[test]
    fn ci_frontend_ready_event_name_is_stable() {
        assert_eq!(CI_FRONTEND_READY_EVENT, "ci-frontend-ready");
    }
}
