use std::path::Path;

// same PRIVATE_ONLY marker set paws' own `games/download.py::so_keys()` checks the installed
// SLSsteam module for - a build that reads a key has its literal name baked into the binary as a
// yaml-cpp key-comparison string, so grepping the loaded module for these names is how paws (and
// now steambro) tells a public SLSsteam build apart from a private/package-capable one without
// ever needing a version number.
const PRIVATE_ONLY: [&str; 6] = ["AdditionalPackageApps", "AdditionalPackages", "DecryptionKeys", "AdditionalDepots", "CloudProxies", "InventoryItems"];

// windows has no single well-known filename for the hook module - it side-loads into steam.exe
// under whatever system dll name the build chose to proxy. these are the names actually seen.
const CANDIDATE_MODULES: [&str; 5] = ["dwmapi.dll", "version.dll", "winmm.dll", "dbghelp.dll", "uxtheme.dll"];

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Every `PRIVATE_ONLY` config key whose literal name is found inside the hook module sitting in
/// `steam_root` - empty if no such module is there (public build, or SLSsteam not installed yet).
/// A real system DLL of these names is a few hundred KB at most; the side-loaded payload is
/// several MB (statically linked LuaJIT/protobuf/yaml-cpp/curl), so size alone tells them apart
/// without needing to parse PE exports.
pub fn build_keys(steam_root: &Path) -> Vec<&'static str> {
    for name in CANDIDATE_MODULES {
        let path = steam_root.join(name);
        let Ok(data) = std::fs::read(&path) else { continue };
        if data.len() < 2_000_000 {
            continue;
        }
        let found: Vec<&'static str> = PRIVATE_ONLY.iter().copied().filter(|k| contains(&data, k.as_bytes())).collect();
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

pub fn reads(steam_root: &Path, key: &str) -> bool {
    build_keys(steam_root).contains(&key)
}

pub fn packages_supported(steam_root: &Path) -> bool {
    let keys = build_keys(steam_root);
    keys.contains(&"AdditionalPackages") || keys.contains(&"AdditionalPackageApps") || keys.contains(&"DecryptionKeys")
}
