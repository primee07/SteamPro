use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const STEAMLESS_ZIP: &[u8] = include_bytes!("../vendor/steamless/steamless.zip");
const DOTNET8_DESKTOP_URL: &str = "https://aka.ms/dotnet/8.0/windowsdesktop-runtime-win-x64.exe";

fn dotnet_exe() -> &'static str {
    let default_path = r"C:\Program Files\dotnet\dotnet.exe";
    if Path::new(default_path).is_file() {
        default_path
    } else {
        "dotnet"
    }
}

/// Checks whether the .NET 8 Desktop Runtime is installed.
pub fn has_dotnet8_desktop() -> bool {
    let mut cmd = Command::new(dotnet_exe());
    cmd.arg("--list-runtimes");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let Ok(out) = cmd.output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout
        .lines()
        .any(|l| l.trim_start().starts_with("Microsoft.WindowsDesktop.App 8."))
}

/// Ensures the .NET 8 Desktop Runtime is installed, installing it if missing.
pub fn ensure_dotnet8_desktop() -> Result<(), String> {
    if has_dotnet8_desktop() {
        return Ok(());
    }

    // Attempt 1: winget (silent, official Microsoft package)
    let mut winget = Command::new("winget");
    winget.args([
        "install",
        "--id",
        "Microsoft.DotNet.DesktopRuntime.8",
        "--exact",
        "--silent",
        "--accept-package-agreements",
        "--accept-source-agreements",
    ]);
    #[cfg(windows)]
    winget.creation_flags(CREATE_NO_WINDOW);
    if let Ok(status) = winget.status() {
        if status.success() && has_dotnet8_desktop() {
            return Ok(());
        }
    }

    // Attempt 2: download official Microsoft .NET 8 Desktop Runtime installer
    let bytes = crate::http::get(DOTNET8_DESKTOP_URL, 180, 120 * 1024 * 1024)
        .map_err(|e| format!("couldn't download .NET 8 Desktop Runtime: {e}"))?;
    let bin_dir = crate::store::data_dir().join("bin");
    std::fs::create_dir_all(&bin_dir)
        .map_err(|e| format!("couldn't create {}: {e}", bin_dir.display()))?;
    let installer = bin_dir.join("windowsdesktop-runtime-win-x64.exe");
    std::fs::write(&installer, &bytes)
        .map_err(|e| format!("couldn't save .NET 8 installer: {e}"))?;

    let mut run = Command::new(&installer);
    run.args(["/install", "/quiet", "/norestart"]);
    #[cfg(windows)]
    run.creation_flags(CREATE_NO_WINDOW);
    let run_res = run.status();
    let _ = std::fs::remove_file(&installer);

    match run_res {
        Ok(s) if s.success() && has_dotnet8_desktop() => Ok(()),
        Ok(s) if s.code() == Some(3010) => Ok(()), // success, reboot required
        Ok(s) => Err(format!(
            ".NET 8 Desktop Runtime install failed (exit {:?}).",
            s.code()
        )),
        Err(e) => Err(format!("couldn't run .NET 8 installer: {e}")),
    }
}

fn ensure_steamless() -> Result<PathBuf, String> {
    let base = crate::store::data_dir().join("bin").join("steamless");
    let exe = base.join("Steamless.CLI.exe");
    let marker = base.join(".bundle_len");
    let expected = STEAMLESS_ZIP.len().to_string();

    let needs_extract = !exe.is_file()
        || !base.join("Plugins").is_dir()
        || std::fs::read_to_string(&marker).ok().as_deref() != Some(expected.as_str());

    if needs_extract {
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base)
            .map_err(|e| format!("couldn't create {}: {e}", base.display()))?;
        let zip_path = base.join("steamless.zip");
        std::fs::write(&zip_path, STEAMLESS_ZIP)
            .map_err(|e| format!("couldn't write steamless bundle: {e}"))?;
        let res = crate::sevenzip::extract_zip(&zip_path, &base);
        let _ = std::fs::remove_file(&zip_path);
        res?;
        let _ = std::fs::write(&marker, &expected);
    }

    if !exe.is_file() {
        return Err("Steamless.CLI.exe missing after extraction.".to_string());
    }
    Ok(exe)
}

/// Runs Steamless (SteamStub DRM remover) on `target`.
/// Returns a short user-facing status message describing the `.unpacked.exe` output.
pub fn run_on_exe(target: &Path) -> Result<String, String> {
    if !target.is_file() {
        return Err(format!("Executable not found: {}", target.display()));
    }
    let cli = ensure_steamless()?;

    let mut cmd = Command::new(&cli);
    cmd.arg("--quiet").arg(target);
    if let Some(dir) = cli.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("couldn't launch Steamless: {e}"))?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let unpacked = PathBuf::from(format!("{}.unpacked.exe", target.display()));

    if out.status.success() && unpacked.is_file() {
        let backup = PathBuf::from(format!("{}.bak", target.display()));
        let created_backup = if backup.exists() {
            std::fs::remove_file(target)
                .map_err(|e| format!("couldn't replace {}: {e}", target.display()))?;
            false
        } else {
            std::fs::rename(target, &backup)
                .map_err(|e| format!("couldn't back up original exe to .bak: {e}"))?;
            true
        };

        if let Err(e) = std::fs::rename(&unpacked, target) {
            if created_backup {
                let _ = std::fs::rename(&backup, target);
            }
            return Err(format!("couldn't move unpacked exe into place: {e}"));
        }

        let exe_name = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("game.exe");
        let bak_name = backup
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("game.exe.bak");
        return Ok(format!(
            "Error Code 54 fixed — replaced {exe_name} (backup: {bak_name})"
        ));
    }

    let detail = stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .last()
        .unwrap_or("No compatible SteamStub variant found.");

    Err(format!("Steamless: {detail}"))
}

#[cfg(windows)]
pub fn pick_exe_dialog() -> Option<PathBuf> {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::{null, null_mut};

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut c_void,
        h_instance: *mut c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_custom_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: *mut c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }

    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_EXPLORER: u32 = 0x0008_0000;

    let filter: Vec<u16> = "Executables (*.exe)\0*.exe\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Select executable for Error Code 54\0"
        .encode_utf16()
        .collect();
    let mut file_buf = vec![0u16; 32_768];

    let mut ofn = OpenFileNameW {
        l_struct_size: size_of::<OpenFileNameW>() as u32,
        hwnd_owner: null_mut(),
        h_instance: null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: null_mut(),
        n_max_custom_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: null(),
        lpstr_title: title.as_ptr(),
        flags: OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: null(),
        l_cust_data: 0,
        lpfn_hook: null_mut(),
        lp_template_name: null(),
        pv_reserved: null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }

    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..len])))
}

#[cfg(not(windows))]
pub fn pick_exe_dialog() -> Option<PathBuf> {
    None
}

