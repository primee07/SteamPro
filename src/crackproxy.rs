//! Downloads, SHA256-verifies and runs the Crack Steam installer (SLSProxy.exe +
//! SLSPayload.dll + SLSInstaller.exe + install.ps1 + updates.yaml) from the
//! AroseEditor/hammer v1.0.7 release - replaces the old single-dwmapi.dll flow
//! entirely, since that approach gets auto-deleted by some games' anti-cheat.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const RELEASE_BASE: &str = "https://github.com/AroseEditor/hammer/releases/download/v1.0.7/";

struct FileSpec {
    name: &'static str,
    sha256: &'static str,
}

// sha256 computed directly off the actual release assets - update both the hash
// and whatever changed on the release together, they're a pair.
const FILES: [FileSpec; 5] = [
    FileSpec { name: "SLSProxy.exe", sha256: "491cf3d602484ccd173ae07f103a44b3f57acda2fbd1c8570f3ff73dd24673ba" },
    FileSpec { name: "SLSPayload.dll", sha256: "62e843529a42313bcbb8ca80e76e5f7699d86a7d3ee4828a7b0d5570fc559731" },
    FileSpec { name: "SLSInstaller.exe", sha256: "b3ae777013f36ae089e57b3dbeaec80981a3f2344dfc42fd1d97f6ff1ebf346c" },
    FileSpec { name: "install.ps1", sha256: "aa891db4414c2587b288cda355000e6d2fcfe6479e8a24376182502bb63b466e" },
    FileSpec { name: "updates.yaml", sha256: "2edf5439298d785f85ed785893fa8d7a2a099476ba64fbd2a895882311c43a2a" },
];

/// Whether Crack Steam is already installed in `steam_root` - the one state
/// install.ps1 itself treats as authoritative (same file `SLSInstaller.exe
/// status` reads).
pub fn is_installed(steam_root: &Path) -> bool {
    steam_root.join("sls-installer-backup").join("state.json").is_file()
}

fn stage_dir() -> PathBuf {
    std::env::temp_dir().join("steambro_crackproxy")
}

fn spec(name: &str) -> &'static FileSpec {
    FILES.iter().find(|f| f.name == name).expect("unknown crackproxy file")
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

fn run_installer(dir: &Path, verb: &str, steam_root: &Path, log: &mut crate::applog::AddLog) -> Result<String, String> {
    let installer = dir.join("SLSInstaller.exe");
    log.step(format!("running {verb} via {}", installer.display()));

    let mut cmd = Command::new(&installer);
    cmd.arg(verb).arg("--steam-dir").arg(steam_root);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().map_err(|e| format!("couldn't run SLSInstaller.exe: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    log.step(format!("installer output:\n{stdout}"));
    if !stderr.is_empty() {
        log.step(format!("installer stderr:\n{stderr}"));
    }

    if !output.status.success() {
        return Err(if !stdout.is_empty() {
            stdout
        } else if !stderr.is_empty() {
            stderr
        } else {
            format!("SLSInstaller.exe {verb} failed with no output")
        });
    }
    Ok(stdout)
}

pub const INSTALL_TOTAL_STEPS: u8 = 3;

pub fn install(steam_root: &Path, mut progress: impl FnMut(u8, &str)) -> Result<String, String> {
    let mut log = crate::applog::AddLog::for_task("crackproxy install");
    let dir = stage_dir();
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("couldn't create staging dir: {e}"))?;

    progress(1, "Downloading installer files…");
    for f in &FILES {
        if let Err(e) = download_and_verify(f, &dir, &mut log) {
            log.step(format!("FAILED: {e}"));
            log.flush();
            return Err(e);
        }
    }

    progress(2, "Installing (this will briefly close and restart Steam)…");
    let result = run_installer(&dir, "install", steam_root, &mut log);
    log.flush();
    let output = result?;

    progress(3, "Done.");
    Ok(if output.is_empty() { "Crack Steam installed.".to_string() } else { output })
}

pub fn uninstall(steam_root: &Path) -> Result<String, String> {
    let mut log = crate::applog::AddLog::for_task("crackproxy uninstall");
    let dir = stage_dir();
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("couldn't create staging dir: {e}"))?;

    for name in ["SLSInstaller.exe", "install.ps1"] {
        if let Err(e) = download_and_verify(spec(name), &dir, &mut log) {
            log.step(format!("FAILED: {e}"));
            log.flush();
            return Err(e);
        }
    }

    let result = run_installer(&dir, "uninstall", steam_root, &mut log);
    log.flush();
    let output = result?;
    Ok(if output.is_empty() { "Crack Steam uninstalled.".to_string() } else { output })
}
