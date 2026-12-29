use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=app.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("app.manifest");
    let ico = Path::new(env!("CARGO_MANIFEST_DIR")).join("app.ico");
    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => {
            println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
            println!("cargo:rustc-link-arg=/MANIFESTUAC:NO");
            println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
        }
        Ok("gnu") => {
            let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
            let rc_path = out_dir.join("manifest.rc");
            let obj_path = out_dir.join("manifest.o");
            let manifest_escaped = manifest.display().to_string().replace('\\', "/");
            let ico_escaped = ico.display().to_string().replace('\\', "/");
            let rc_body = if ico.exists() {
                format!("1 24 \"{manifest_escaped}\"\n1 ICON \"{ico_escaped}\"\n")
            } else {
                format!("1 24 \"{manifest_escaped}\"\n")
            };
            std::fs::write(&rc_path, rc_body)
                .expect("failed to write manifest.rc");

            let windres = ["windres", "x86_64-w64-mingw32-windres"]
                .into_iter()
                .find(|bin| {
                    Command::new(bin)
                        .arg("--version")
                        .output()
                        .map(|o| o.status.success())
                        .unwrap_or(false)
                })
                .expect("windres not found in PATH");

            let status = Command::new(windres)
                .arg("-i")
                .arg(&rc_path)
                .arg("-o")
                .arg(&obj_path)
                .arg("-O")
                .arg("coff")
                .status()
                .expect("failed to run windres");
            assert!(status.success(), "windres failed to compile manifest.rc");

            println!("cargo:rustc-link-arg-bins={}", obj_path.display());
        }
        _ => {}
    }
}
