fn main() {
    #[cfg(windows)]
    {
        if let Err(err) = stage_conpty() {
            // Missing ConPTY is non-fatal: portable-pty falls back to system ConPTY.
            println!("cargo:warning=ConPTY sideload staging skipped: {err}");
        }
    }

    tauri_build::build()
}

#[cfg(windows)]
fn stage_conpty() -> Result<(), String> {
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    let arch = conpty_arch()?;
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?);
    let repo_root = manifest_dir
        .join("../../..")
        .canonicalize()
        .map_err(|e| format!("resolve repo root: {e}"))?;
    let src_dir = repo_root.join("third_party/conpty/out").join(arch);
    let dll = src_dir.join("conpty.dll");
    let host = src_dir.join("OpenConsole.exe");
    if !dll.is_file() || !host.is_file() {
        return Err(format!(
            "run `node scripts/fetch-conpty.mjs --arch {arch}` (missing {})",
            src_dir.display()
        ));
    }

    // Stage for tauri.windows.conf.json resources and copy beside target binaries.
    let staged = manifest_dir.join("conpty");
    fs::create_dir_all(&staged).map_err(|e| e.to_string())?;
    copy_file(&dll, &staged.join("conpty.dll"))?;
    copy_file(&host, &staged.join("OpenConsole.exe"))?;

    if let Ok(profile) = env::var("PROFILE") {
        let target_root = env::var("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| repo_root.join("target"));
        let dest_dirs = [
            target_root.join(&profile),
            target_root.join("x86_64-pc-windows-msvc").join(&profile),
            target_root.join("aarch64-pc-windows-msvc").join(&profile),
            target_root.join("i686-pc-windows-msvc").join(&profile),
        ];
        for dir in dest_dirs {
            if dir.parent().map(|p| p.is_dir()).unwrap_or(false) {
                let _ = fs::create_dir_all(&dir);
                let _ = copy_file(&dll, &dir.join("conpty.dll"));
                let _ = copy_file(&host, &dir.join("OpenConsole.exe"));
            }
        }
    }

    println!(
        "cargo:rerun-if-changed={}",
        src_dir.join("conpty.dll").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        src_dir.join("OpenConsole.exe").display()
    );
    println!("cargo:warning=Staged bundled ConPTY ({arch}) for portable-pty sideload");
    Ok(())
}

#[cfg(windows)]
fn copy_file(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    std::fs::copy(from, to)
        .map_err(|e| format!("copy {} → {}: {e}", from.display(), to.display()))?;
    Ok(())
}

#[cfg(windows)]
fn conpty_arch() -> Result<&'static str, String> {
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("aarch64") || target.contains("arm64") {
        Ok("arm64")
    } else if target.contains("i686") || target.contains("i586") || target.starts_with("x86-") {
        Ok("x86")
    } else {
        Ok("x64")
    }
}
