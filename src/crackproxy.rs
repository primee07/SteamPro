//! Downloads, SHA256-verifies and runs the Crack Steam IFEO loader (SLSLoader.exe
//! + SLSPayload.dll + updates.yaml) from the AroseEditor/hammer v1.0.7 release.
//!
//! SLSLoader.exe registers itself as the IFEO debugger for steam.exe (no exe
//! rename, no PowerShell middleman) - every normal steam.exe launch is
//! transparently redirected through it, which creates the real client under
//! DEBUG_ONLY_THIS_PROCESS (so the IFEO entry never recurses into itself),
//! injects SLSPayload.dll once the client's modules are guaranteed mapped (the
//! Windows debug-event API, not a suspended-process poll loop), then resumes it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const RELEASE_BASE: &str = "https://github.com/AroseEditor/hammer/releases/download/v1.0.7/";

const IFEO_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\steam.exe";

struct FileSpec {
    name: &'static str,
    sha256: &'static str,
}

// sha256 computed directly off the actual release assets - update both the hash
// and whatever changed on the release together, they're a pair.
const FILES: [FileSpec; 3] = [
    FileSpec { name: "SLSLoader.exe", sha256: "91c63787d2018ef8159f046a5951a8f6e64683419a8a896c22cc9f243a945f27" },
    FileSpec { name: "SLSPayload.dll", sha256: "b2d7215bb4ce7dc5e48214576fdf1ddc4c48b78dbcb22d733b9a26653b551570" },
    FileSpec { name: "updates.yaml", sha256: "2edf5439298d785f85ed785893fa8d7a2a099476ba64fbd2a895882311c43a2a" },
];

/// Whether Crack Steam is already installed: the IFEO Debugger entry for
/// steam.exe points at an SLSLoader.exe - the one state SLSLoader.exe itself
/// writes on `--install` and clears on `--uninstall`.
pub fn is_installed(_steam_root: &Path) -> bool {
    #[cfg(windows)]
    {
        crate::steam_local::reg_query_value(IFEO_KEY, "Debugger")
            .map(|v| v.to_ascii_lowercase().contains("slsloader.exe"))
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn stage_dir() -> PathBuf {
    std::env::temp_dir().join("steambro_crackproxy")
}

fn fetch_with_fallback(url: &str, name: &str, log: &mut crate::applog::AddLog) -> Result<Vec<u8>, String> {
    const MAX: usize = 64 * 1024 * 1024;
    match crate::http::get(url, 120, MAX) {
        Ok(b) => Ok(b),
        Err(e) => {
            log.step(format!("WinHTTP couldn't fetch {name} ({e}) - retrying via curl.exe"));
            crate::http::get_via_curl(url, 120, MAX)
                .map_err(|c| format!("couldn't download {name}: WinHTTP: {e}; curl.exe: {c}"))
        }
    }
}

fn download_and_verify(spec: &FileSpec, dest_dir: &Path, log: &mut crate::applog::AddLog) -> Result<(), String> {
    let url = format!("{RELEASE_BASE}{}", spec.name);
    log.step(format!("downloading {}", spec.name));
    let bytes = fetch_with_fallback(&url, spec.name, log)?;
    let got = crate::sha256::hex_digest(&bytes);
    if !got.eq_ignore_ascii_case(spec.sha256) {
        return Err(format!(
            "{} failed its integrity check (expected {}, got {got}) - the download was corrupted or the release changed without updating this build",
            spec.name, spec.sha256
        ));
    }
    fs::write(dest_dir.join(spec.name), &bytes).map_err(|e| format!("couldn't write {}: {e}", spec.name))?;
    log.step(format!("{} downloaded and verified ok ({} bytes)", spec.name, bytes.len()));
    Ok(())
}

fn run_loader(dir: &Path, verb: &str, log: &mut crate::applog::AddLog) -> Result<String, String> {
    let loader = dir.join("SLSLoader.exe");
    log.step(format!("running {verb} via {}", loader.display()));

    let mut cmd = Command::new(&loader);
    cmd.arg(verb);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().map_err(|e| format!("couldn't run SLSLoader.exe: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    log.step(format!("loader exit: {}", output.status));
    if !stdout.is_empty() {
        log.step(format!("loader stdout:\n{stdout}"));
    }
    if !stderr.is_empty() {
        log.step(format!("loader stderr:\n{stderr}"));
    }

    if !output.status.success() {
        return Err(if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("SLSLoader.exe {verb} failed with no output")
        });
    }
    Ok(stdout)
}

pub const INSTALL_TOTAL_STEPS: u8 = 2;

pub fn install(steam_root: &Path, mut progress: impl FnMut(u8, &str)) -> Result<String, String> {
    let mut log = crate::applog::AddLog::for_task("crackproxy install");
    log.step(format!("steam root: {}", steam_root.display()));
    let dir = stage_dir();
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("couldn't create staging dir: {e}"))?;

    progress(1, "Downloading and verifying the loader…");
    for f in &FILES {
        if let Err(e) = download_and_verify(f, &dir, &mut log) {
            log.step(format!("FAILED: {e}"));
            log.flush();
            return Err(e);
        }
    }

    progress(2, "Installing (this will briefly close and restart Steam)…");
    let result = run_loader(&dir, "--install", &mut log);
    log.flush();
    let output = result?;

    Ok(if output.is_empty() { "Crack Steam installed.".to_string() } else { output })
}

fn installed_loader_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let raw = crate::steam_local::reg_query_value(IFEO_KEY, "Debugger")?;
        let trimmed = raw.trim().trim_matches('"');
        let exe_path = Path::new(trimmed);
        exe_path.parent().map(|p| p.to_path_buf())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn cleanup_loader_files(dirs: &[PathBuf], log: &mut crate::applog::AddLog) -> (usize, Vec<String>) {
    let mut removed = 0usize;
    let mut failed = Vec::new();
    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        for spec in &FILES {
            let path = dir.join(spec.name);
            if !path.exists() {
                continue;
            }
            let mut ok = fs::remove_file(&path).is_ok();
            if !ok {
                // Process shutdown from --uninstall may release DLL/EXE locks shortly after exit.
                for _ in 0..10 {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    if !path.exists() || fs::remove_file(&path).is_ok() {
                        ok = true;
                        break;
                    }
                }
            }
            if ok {
                removed += 1;
                log.step(format!("deleted {}", path.display()));
            } else {
                log.step(format!("could not delete {} (still locked?)", path.display()));
                failed.push(path.display().to_string());
            }
        }
    }
    (removed, failed)
}

pub fn uninstall(steam_root: &Path) -> Result<String, String> {
    let mut log = crate::applog::AddLog::for_task("crackproxy uninstall");
    let loader_dir = installed_loader_dir();
    if let Some(d) = &loader_dir {
        log.step(format!("IFEO loader dir before uninstall: {}", d.display()));
    }
    let dir = stage_dir();
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("couldn't create staging dir: {e}"))?;

    if let Err(e) = download_and_verify(&FILES[0], &dir, &mut log) {
        log.step(format!("FAILED: {e}"));
        log.flush();
        return Err(e);
    }

    let result = run_loader(&dir, "--uninstall", &mut log);
    let mut target_dirs = vec![steam_root.to_path_buf()];
    if let Some(d) = loader_dir {
        if !target_dirs.iter().any(|existing| existing == &d) {
            target_dirs.push(d);
        }
    }
    let (removed, failed) = cleanup_loader_files(&target_dirs, &mut log);
    let _ = fs::remove_dir_all(&dir);
    log.flush();

    let output = result?;
    if !failed.is_empty() {
        return Err(format!(
            "IFEO unloaded, but couldn't delete {} file(s): {}",
            failed.len(),
            failed.join(", ")
        ));
    }
    Ok(if output.is_empty() {
        if removed > 0 {
            format!("Crack Steam uninstalled ({removed} file(s) removed).")
        } else {
            "Crack Steam uninstalled.".to_string()
        }
    } else if removed > 0 {
        format!("{output} ({removed} file(s) removed.)")
    } else {
        output
    })
}
