use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

// vendored 7za.exe (7-Zip.CommandLine nuget package, x86 build - runs on both 32/64-bit windows),
// embedded so the exe stays a single self-contained binary. windows' own tar.exe (bsdtar) can read
// deflate zips too, but it's an unreliable call in practice here - 7za is the real, proven tool.
const SEVEN_ZA: &[u8] = include_bytes!("../vendor/7za/7za.exe");

fn seven_za_path() -> Result<PathBuf, String> {
    let dir = crate::store::data_dir().join("bin");
    std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't create {}: {e}", dir.display()))?;
    let path = dir.join("7za.exe");
    let needs_write = std::fs::metadata(&path).map(|m| m.len() as usize != SEVEN_ZA.len()).unwrap_or(true);
    if needs_write {
        std::fs::write(&path, SEVEN_ZA).map_err(|e| format!("couldn't write 7za.exe: {e}"))?;
    }
    Ok(path)
}

/// Extracts every entry of `zip_path` into `dest` (created if missing).
pub fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| format!("couldn't create {}: {e}", dest.display()))?;
    let exe = seven_za_path()?;
    let mut cmd = Command::new(exe);
    cmd.arg("x").arg(zip_path).arg(format!("-o{}", dest.display())).args(["-y", "-bd"]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().map_err(|e| format!("couldn't run 7za: {e}"))?;
    if !out.status.success() {
        return Err(format!("7za extract failed: {}", String::from_utf8_lossy(&out.stdout).trim()));
    }
    Ok(())
}

/// All files under `root` (recursively) whose extension matches `ext`, case-insensitive.
pub fn find_files_by_ext(root: &Path, ext: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(root, ext, &mut out);
    out
}

fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, ext, out);
        } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
            out.push(path);
        }
    }
}
