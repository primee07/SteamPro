use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub struct LuaBundle {
    pub app_ids: Vec<u64>,
    pub decryption_keys: BTreeMap<u64, String>,
    pub manifest_ids: BTreeMap<u64, u64>,
    pub app_tokens: BTreeMap<u64, u64>,
    pub dlc_names: BTreeMap<u64, String>,
    pub names: BTreeMap<u64, String>,
}

fn matching_paren(text: &[u8], open_i: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut quote: u8 = 0;
    let mut i = open_i;
    while i < text.len() {
        let ch = text[i];
        if quote != 0 {
            if ch == b'\\' && i + 1 < text.len() {
                i += 2;
                continue;
            }
            if ch == quote {
                quote = 0;
            }
        } else if ch == b'"' || ch == b'\'' {
            quote = ch;
        } else if ch == b'(' {
            depth += 1;
        } else if ch == b')' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn split_args(s: &str) -> Vec<String> {
    let bytes = s.as_bytes();
    let mut parts = Vec::new();
    let mut buf = String::new();
    let mut quote: u8 = 0;
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        if quote != 0 {
            buf.push(ch as char);
            if ch == b'\\' && i + 1 < bytes.len() {
                buf.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if ch == quote {
                quote = 0;
            }
        } else if ch == b'"' || ch == b'\'' {
            quote = ch;
            buf.push(ch as char);
        } else if ch == b',' {
            parts.push(std::mem::take(&mut buf));
        } else {
            buf.push(ch as char);
        }
        i += 1;
    }
    parts.push(buf);
    parts
        .into_iter()
        .map(|p| p.trim().trim_matches('"').trim_matches('\'').trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn is_hex_key(s: &str) -> bool {
    s.len() >= 32 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Same window paws' `lua.py::parse_call` scans: up to 300 chars right after a call's closing
/// paren, first `-- ...` up to the line end - almost always the game/DLC's real display name.
fn extract_comment(text: &str, after: usize) -> String {
    if after >= text.len() || !text.is_char_boundary(after) {
        return String::new();
    }
    let mut end = (after + 300).min(text.len());
    while end < text.len() && !text.is_char_boundary(end) {
        end += 1;
    }
    let window = &text[after..end];
    let Some(dash) = window.find("--") else { return String::new() };
    let rest = &window[dash + 2..];
    let line_end = rest.find('\n').unwrap_or(rest.len());
    rest[..line_end].trim().to_string()
}

/// Parses a GreenLuma/SLSsteam-style lua unlocker file: `addappid(id[,flag][,"key"])`,
/// `setmanifestid(depot, manifestid)`, `addtoken(appid, token)`, `setdepotkey(depot, "key")`,
/// `adddlc(parent, dlc, "name")` - same command set and argument shape paws' own lua.py parses.
pub fn parse_lua(text: &str) -> LuaBundle {
    let mut bundle = LuaBundle {
        app_ids: Vec::new(),
        decryption_keys: BTreeMap::new(),
        manifest_ids: BTreeMap::new(),
        app_tokens: BTreeMap::new(),
        dlc_names: BTreeMap::new(),
        names: BTreeMap::new(),
    };
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = bytes[i];
        let is_ident_start = ch.is_ascii_alphabetic() || ch == b'_';
        let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_' || bytes[i - 1] == b'.');
        if is_ident_start && prev_ok {
            let start = i;
            let mut j = i;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            let mut k = j;
            while k < bytes.len() && (bytes[k] as char).is_whitespace() {
                k += 1;
            }
            if k < bytes.len() && bytes[k] == b'(' {
                if let Some(close) = matching_paren(bytes, k) {
                    let command = text[start..j].to_ascii_lowercase();
                    let args_str = &text[k + 1..close];
                    let args = split_args(args_str);
                    let comment = extract_comment(text, close + 1);
                    match command.as_str() {
                        "setdepotkey" => {
                            if args.len() >= 2 && is_hex_key(&args[args.len() - 1]) {
                                if let Ok(depot) = args[0].parse::<u64>() {
                                    bundle.decryption_keys.insert(depot, args[args.len() - 1].to_lowercase());
                                }
                            }
                        }
                        "addappid" | "addapptoken" => {
                            if let Ok(app_id) = args.first().map(|s| s.as_str()).unwrap_or("").parse::<u64>() {
                                bundle.app_ids.push(app_id);
                                if !comment.is_empty() {
                                    bundle.names.entry(app_id).or_insert(comment);
                                }
                                if args.len() >= 2 && is_hex_key(&args[args.len() - 1]) {
                                    bundle.decryption_keys.insert(app_id, args[args.len() - 1].to_lowercase());
                                }
                            }
                        }
                        "addtoken" => {
                            if args.len() >= 2 {
                                if let (Ok(a), Ok(t)) = (args[0].parse::<u64>(), args[1].parse::<u64>()) {
                                    bundle.app_tokens.insert(a, t);
                                }
                            }
                        }
                        "setmanifestid" => {
                            if args.len() >= 2 {
                                if let (Ok(d), Ok(m)) = (args[0].parse::<u64>(), args[1].parse::<u64>()) {
                                    bundle.manifest_ids.insert(d, m);
                                }
                            }
                        }
                        "adddlc" | "adddlcname" => {
                            let ids: Vec<&String> = args.iter().filter(|a| a.chars().all(|c| c.is_ascii_digit()) && !a.is_empty()).collect();
                            if ids.len() >= 2 {
                                let name = args.iter().find(|a| !a.chars().all(|c| c.is_ascii_digit()));
                                if let Ok(dlc) = ids[ids.len() - 1].parse::<u64>() {
                                    bundle.dlc_names.entry(dlc).or_insert_with(|| name.cloned().unwrap_or(comment));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    bundle.app_ids.sort_unstable();
    bundle.app_ids.dedup();
    bundle
}

/// Same filename rule as paws' `manifest/bundle.py::add_manifest_file`
/// (`(?:manifest_)?(\d+)_(\d+)\.manifest$`, matched anywhere, not just a full-string match): the
/// trailing `<depot>_<manifest>.manifest` is what names a standalone manifest file, whatever a
/// mirror chose to prefix it with - trusting the archive's own filename instead breaks the lookup
/// SLSsteam's depotcache scan does by exact `<depot>_<manifest>.manifest` name.
fn parse_manifest_filename(name: &str) -> Option<(u64, u64)> {
    let lower = name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".manifest")?;
    let bytes = stem.as_bytes();
    let mut i = bytes.len();
    while i > 0 && bytes[i - 1].is_ascii_digit() {
        i -= 1;
    }
    let manifest_start = i;
    if manifest_start == bytes.len() || manifest_start == 0 || bytes[manifest_start - 1] != b'_' {
        return None;
    }
    let underscore = manifest_start - 1;
    let mut k = underscore;
    while k > 0 && bytes[k - 1].is_ascii_digit() {
        k -= 1;
    }
    let depot_start = k;
    if depot_start == underscore {
        return None;
    }
    let depot: u64 = stem[depot_start..underscore].parse().ok()?;
    let manifest: u64 = stem[manifest_start..].parse().ok()?;
    Some((depot, manifest))
}

fn slssteam_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(appdata).join("SLSsteam"));
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let p = PathBuf::from(profile).join(".config").join("SLSsteam");
        if !dirs.iter().any(|d| d == &p) {
            dirs.push(p);
        }
    }
    dirs
}

/// Returns every existing `config.yaml` across `%AppData%\SLSsteam` and
/// `%USERPROFILE%\.config\SLSsteam` (or any existing `SLSsteam` directory if
/// `config.yaml` hasn't been created yet).
pub fn find_all_config_paths() -> Vec<PathBuf> {
    let dirs = slssteam_dirs();
    let files: Vec<PathBuf> = dirs
        .iter()
        .map(|d| d.join("config.yaml"))
        .filter(|p| p.is_file())
        .collect();
    if !files.is_empty() {
        return files;
    }
    dirs.into_iter()
        .filter(|d| d.is_dir())
        .map(|d| d.join("config.yaml"))
        .collect()
}

/// `%AppData%\SLSsteam\config.yaml`, then `%USERPROFILE%\.config\SLSsteam\config.yaml` - this is
/// the exact, only fallback chain the real hook's own source uses (`config.cpp::getConfigDir`,
/// Windows branch).
pub fn find_config_path() -> Option<PathBuf> {
    find_all_config_paths().into_iter().next()
}

/// Returns existing SLSsteam `config.yaml` path(s), or creates the default
/// `%AppData%\SLSsteam` (or `%USERPROFILE%\.config\SLSsteam`) directory and
/// returns its `config.yaml` path so native add works even on a fresh install
/// with no `paws` CLI present.
pub fn ensure_config_paths() -> Result<Vec<PathBuf>, String> {
    let existing = find_all_config_paths();
    if !existing.is_empty() {
        return Ok(existing);
    }
    let dir = slssteam_dirs()
        .into_iter()
        .next()
        .ok_or_else(|| "could not determine APPDATA or USERPROFILE for SLSsteam config.yaml".to_string())?;
    fs::create_dir_all(&dir)
        .map_err(|e| format!("couldn't create SLSsteam directory {}: {e}", dir.display()))?;
    Ok(vec![dir.join("config.yaml")])
}

fn read_lines(path: &PathBuf) -> std::io::Result<Vec<String>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path)?;
    Ok(text.lines().map(|l| l.to_string()).collect())
}

fn write_lines(path: &PathBuf, lines: &[String]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = lines.join("\n");
    text.push('\n');
    fs::write(path, text)
}

fn section_header_index(lines: &[String], section: &str) -> Option<usize> {
    lines.iter().position(|l| {
        let trimmed = l.trim_end();
        trimmed == format!("{section}:") || trimmed.starts_with(&format!("{section}: ["))
    })
}

fn block_end(lines: &[String], header: usize) -> usize {
    let mut i = header + 1;
    while i < lines.len() {
        let l = &lines[i];
        if l.trim().is_empty() {
            i += 1;
            continue;
        }
        if !l.starts_with(' ') && !l.starts_with('\t') {
            return i;
        }
        i += 1;
    }
    lines.len()
}

fn open_inline_block(lines: &mut Vec<String>, header: usize) {
    let line = lines[header].clone();
    let (key, rest) = line.split_once(':').unwrap_or((&line, ""));
    let value = rest.split("#").next().unwrap_or("").trim();
    if !(value.starts_with('[') && value.ends_with(']')) {
        return;
    }
    let items: Vec<String> = value[1..value.len() - 1]
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let mut replacement = vec![format!("{key}:")];
    replacement.extend(items.into_iter().map(|it| format!("  - {it}")));
    lines.splice(header..header + 1, replacement);
}

/// id-only block (`AppIds`/`AdditionalApps`/`AdditionalDepots`): `  - {id} # {name}`.
fn ensure_list_entry(lines: &mut Vec<String>, section: &str, id: u64, name: &str) -> bool {
    let rendered = format!("  - {id} # {name}");
    match section_header_index(lines, section) {
        None => {
            if let Some(last) = lines.last() {
                if !last.trim().is_empty() {
                    lines.push(String::new());
                }
            }
            lines.push(format!("{section}:"));
            lines.push(rendered);
            true
        }
        Some(header) => {
            open_inline_block(lines, header);
            let end = block_end(lines, header);
            let needle = id.to_string();
            for l in &lines[header + 1..end] {
                let t = l.trim_start();
                if let Some(stripped) = t.strip_prefix('-') {
                    let item = stripped.trim().split('#').next().unwrap_or("").trim();
                    if item == needle {
                        return false;
                    }
                }
            }
            lines.insert(header + 1, rendered);
            true
        }
    }
}

/// `id: value` map block (`DecryptionKeys`/`ManifestIds`/`AppTokens`).
fn ensure_map_entry(lines: &mut Vec<String>, section: &str, id: u64, rendered_value: &str) -> bool {
    let rendered = format!("  {id}: {rendered_value}");
    match section_header_index(lines, section) {
        None => {
            if let Some(last) = lines.last() {
                if !last.trim().is_empty() {
                    lines.push(String::new());
                }
            }
            lines.push(format!("{section}:"));
            lines.push(rendered);
            true
        }
        Some(header) => {
            open_inline_block(lines, header);
            let end = block_end(lines, header);
            let needle = format!("{id}:");
            // a re-add (the user clicking Add again on an already-added game, or a newer bundle
            // for the same game) can carry a genuinely different key/manifest id than what's
            // already here - skipping it silently kept the game stuck on stale data instead of
            // actually refreshing it, so an existing row with different content gets replaced,
            // not left alone.
            for i in header + 1..end {
                if lines[i].trim_start().starts_with(&needle) {
                    if lines[i].trim_end() == rendered.trim_end() {
                        return false;
                    }
                    lines[i] = rendered;
                    return true;
                }
            }
            lines.insert(header + 1, rendered);
            true
        }
    }
}

fn ensure_dlc_entry(lines: &mut Vec<String>, appid: u64, dlc: u64, name: &str) -> bool {
    let section = "DlcData";
    let key_line = format!("{appid}:");
    let item_line = format!("    {dlc}: \"{name}\"");
    match section_header_index(lines, section) {
        None => {
            if let Some(last) = lines.last() {
                if !last.trim().is_empty() {
                    lines.push(String::new());
                }
            }
            lines.push(format!("{section}:"));
            lines.push(format!("  {key_line}"));
            lines.push(item_line);
            true
        }
        Some(header) => {
            open_inline_block(lines, header);
            let end = block_end(lines, header);
            let child_key = format!("  {key_line}");
            if let Some(at) = lines[header + 1..end].iter().position(|l| l.trim_end() == child_key.trim_end()).map(|p| p + header + 1) {
                let mut child_end = at + 1;
                let needle = format!("{dlc}:");
                while child_end < end && lines[child_end].starts_with("    ") {
                    if lines[child_end].trim_start().starts_with(&needle) {
                        if lines[child_end].trim_end() == item_line.trim_end() {
                            return false;
                        }
                        lines[child_end] = item_line;
                        return true;
                    }
                    child_end += 1;
                }
                lines.insert(child_end, item_line);
            } else {
                lines.insert(header + 1, item_line);
                lines.insert(header + 1, child_key);
            }
            true
        }
    }
}

fn ensure_scalar_yes(lines: &mut Vec<String>, key: &str) {
    if let Some(i) = lines.iter().position(|l| l.trim_start().starts_with(&format!("{key}:"))) {
        lines[i] = format!("{key}: yes");
    } else {
        lines.push(format!("{key}: yes"));
    }
}

fn top_level_scalar_index(lines: &[String], key: &str) -> Option<usize> {
    let needle = format!("{key}:");
    lines.iter().position(|l| !l.starts_with(' ') && !l.starts_with('\t') && l.starts_with(&needle))
}

fn render_scalar_value(value: &str) -> String {
    if value.is_empty() {
        return "\"\"".to_string();
    }
    let starts_special = value
        .chars()
        .next()
        .map(|c| "-?:,[]{}#&*!|>'\"%@`".contains(c))
        .unwrap_or(false);
    let needs_quotes = value.contains(": ")
        || value.trim_end().ends_with(':')
        || value.contains(" #")
        || value != value.trim()
        || starts_special;
    if !needs_quotes {
        return value.to_string();
    }
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn unquote_scalar(value: &str) -> String {
    let text = value.trim();
    if text.len() >= 2 {
        let first = text.chars().next().unwrap();
        let last = text.chars().last().unwrap();
        if first == last && (first == '"' || first == '\'') {
            let body = &text[first.len_utf8()..text.len() - last.len_utf8()];
            if first == '"' {
                return body.replace("\\\"", "\"").replace("\\\\", "\\");
            }
            return body.to_string();
        }
    }
    text.to_string()
}

/// Counts the data rows under a list/map section header (`AppIds`, `DlcData`, `CDKeys`, ...), for
/// a read-only "N rows" display instead of a full per-row editor.
pub fn count_section_rows(section: &str) -> usize {
    let Some(path) = find_config_path() else { return 0 };
    let Ok(lines) = read_lines(&path) else { return 0 };
    let Some(header) = section_header_index(&lines, section) else { return 0 };
    let header_line = lines[header].trim_end();
    if let Some(inline) = header_line.split_once(':').map(|(_, v)| v.trim()) {
        if inline.starts_with('[') && inline.ends_with(']') {
            let inner = &inline[1..inline.len() - 1];
            return inner.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).count();
        }
    }
    let end = block_end(&lines, header);
    lines[header + 1..end].iter().filter(|l| !l.trim().is_empty()).count()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FakeAppIdEntry {
    pub app_id: u64,
    pub fake_app_id: u64,
    pub comment: Option<String>,
}

fn parse_fake_app_ids_from_lines(lines: &[String]) -> Vec<FakeAppIdEntry> {
    let Some(header) = section_header_index(lines, "FakeAppIds") else {
        return Vec::new();
    };
    let end = block_end(lines, header);
    let mut entries = Vec::new();
    for line in &lines[header + 1..end] {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (body, inline_comment) = match trimmed.split_once('#') {
            Some((b, c)) => (b.trim(), Some(c.trim().to_string()).filter(|s| !s.is_empty())),
            None => (trimmed, None),
        };
        let Some((k, v)) = body.split_once(':') else {
            continue;
        };
        let Ok(app_id) = k.trim().parse::<u64>() else {
            continue;
        };
        let Ok(fake_app_id) = unquote_scalar(v.trim()).parse::<u64>() else {
            continue;
        };
        let comment = inline_comment.or_else(|| resolved_name(lines, app_id));
        entries.push(FakeAppIdEntry {
            app_id,
            fake_app_id,
            comment,
        });
    }
    entries
}

fn set_fake_app_id_in_lines(
    lines: &mut Vec<String>,
    app_id: u64,
    fake_app_id: u64,
    comment: Option<&str>,
) -> bool {
    let existing_comment = section_header_index(lines, "FakeAppIds").and_then(|header| {
        let end = block_end(lines, header);
        let needle = format!("{app_id}:");
        lines[header + 1..end].iter().find_map(|l| {
            if !l.trim_start().starts_with(&needle) {
                return None;
            }
            l.split_once('#')
                .map(|(_, c)| c.trim().to_string())
                .filter(|c| !c.is_empty())
        })
    });
    let final_comment = comment
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|c| c.to_string())
        .or(existing_comment);
    let rendered = match final_comment {
        Some(c) => format!("{fake_app_id} # {c}"),
        None => fake_app_id.to_string(),
    };
    ensure_map_entry(lines, "FakeAppIds", app_id, &rendered)
}

fn remove_fake_app_id_in_lines(lines: &mut Vec<String>, app_id: u64) -> bool {
    remove_id_from_list(lines, "FakeAppIds", app_id) > 0
}

/// Lists all `FakeAppIds` mappings (`app_id: fake_app_id`) from `config.yaml`, resolving known
/// game names from `AppIds`/`AdditionalApps`/`AdditionalPackageApps` when a row has no inline
/// comment.
pub fn list_fake_app_ids() -> Vec<FakeAppIdEntry> {
    let Some(path) = find_config_path() else { return Vec::new() };
    let Ok(lines) = read_lines(&path) else { return Vec::new() };
    parse_fake_app_ids_from_lines(&lines)
}

/// Adds or updates a `FakeAppIds` mapping in `config.yaml`, matching SLSsteam's map syntax
/// (`  <app_id>: <fake_app_id>` with optional `# <comment>`).
pub fn set_fake_app_id(
    app_id: u64,
    fake_app_id: u64,
    comment: Option<&str>,
) -> Result<bool, String> {
    let paths = find_all_config_paths();
    if paths.is_empty() {
        return Err("config.yaml not found".to_string());
    }
    let mut any_changed = false;
    for path in paths {
        let mut lines = read_lines(&path).map_err(|e| format!("couldn't read config.yaml: {e}"))?;
        let changed = set_fake_app_id_in_lines(&mut lines, app_id, fake_app_id, comment);
        if changed {
            write_lines(&path, &lines).map_err(|e| format!("couldn't write config.yaml: {e}"))?;
            any_changed = true;
        }
    }
    Ok(any_changed)
}

/// Removes a `FakeAppIds` entry by `app_id` from `config.yaml`.
pub fn remove_fake_app_id(app_id: u64) -> Result<bool, String> {
    let paths = find_all_config_paths();
    if paths.is_empty() {
        return Err("config.yaml not found".to_string());
    }
    let mut any_removed = false;
    for path in paths {
        let mut lines = read_lines(&path).map_err(|e| format!("couldn't read config.yaml: {e}"))?;
        let removed = remove_fake_app_id_in_lines(&mut lines, app_id);
        if removed {
            write_lines(&path, &lines).map_err(|e| format!("couldn't write config.yaml: {e}"))?;
            any_removed = true;
        }
    }
    Ok(any_removed)
}

/// Reads a single top-level scalar field (`FakeWalletBalance`, `SafeMode`, ...) straight out of
/// config.yaml, unquoting it the same way paws' own YAML reader would.
pub fn get_scalar(key: &str) -> Option<String> {
    let path = find_config_path()?;
    let lines = read_lines(&path).ok()?;
    let i = top_level_scalar_index(&lines, key)?;
    let rest = lines[i].splitn(2, ':').nth(1)?;
    let value_part = rest.split(" #").next().unwrap_or("").trim();
    Some(unquote_scalar(value_part))
}

/// Writes a single top-level scalar field, replicating paws' `scalars.py::_render_value` quoting
/// rules exactly so SLSsteam's own yaml reader keeps booleans/numbers typed instead of them
/// turning into quoted strings.
pub fn set_scalar(key: &str, value: &str) -> Result<bool, String> {
    let paths = find_all_config_paths();
    if paths.is_empty() {
        return Err("config.yaml not found".to_string());
    }
    let rendered = format!("{key}: {}", render_scalar_value(value));
    let mut any_changed = false;
    for path in paths {
        let mut lines = read_lines(&path).map_err(|e| format!("couldn't read config.yaml: {e}"))?;
        let changed = match top_level_scalar_index(&lines, key) {
            Some(i) => {
                if lines[i].trim_end() == rendered.trim_end() {
                    false
                } else {
                    lines[i] = rendered.clone();
                    true
                }
            }
            None => {
                lines.push(rendered.clone());
                true
            }
        };
        if changed {
            write_lines(&path, &lines).map_err(|e| format!("couldn't write config.yaml: {e}"))?;
            any_changed = true;
        }
    }
    Ok(any_changed)
}

/// Writes a parsed lua bundle straight into config.yaml, replicating paws' own surgical line
/// editor (append-after-header, duplicate-by-id skip, same section item formats as
/// `paws/data/sls_sections.json`), plus the two things a bare config.yaml write alone never
/// covers (both confirmed present in paws' own `games/apply.py`/`steam/vdf.py`, and both load-
/// bearing: a build with neither still "adds" the game on screen without it ever actually
/// unlocking): the single ownership-override row routed to whichever section this specific
/// SLSsteam build actually reads (`AdditionalPackageApps` on a private build, `AdditionalApps` as
/// the public fallback - see `sls_build`), and every depot decryption key injected straight into
/// Steam's own `config.vdf` (see `vdf::inject_depot_keys`), which is what Steam's real depot
/// downloader reads regardless of whether SLSsteam's own `KeyCache::sync()` ever reconciles
/// config.yaml's copy into it.
pub fn add_game_native(appid: u64, name: &str, lua_text: &str) -> Result<String, String> {
    let mut log = crate::applog::AddLog::new(appid);
    let result = add_bundle_native(appid, name, lua_text, &[], None, &mut log);
    log.flush();
    result
}

/// Same as `add_game_native`, but also copies every `.manifest` file in `manifest_files` into
/// Steam's depotcache (renamed to the canonical `<depot>_<manifest>.manifest` the file's own name
/// resolves to, not whatever name the source archive gave it) and injects every parsed depot key
/// into `config.vdf`. `log` collects a step-by-step trace of what actually happened, written to
/// `%LOCALAPPDATA%\SteamBro\logs\add-game.log` by the caller.
fn apply_bundle_to_lines(
    lines: &mut Vec<String>,
    appid: u64,
    name: &str,
    bundle: &LuaBundle,
    real_apps: &[u64],
    keep_depot_ids: &std::collections::HashSet<u64>,
    package_capable: bool,
) -> (usize, Vec<String>, Vec<(String, String)>) {
    let entry_name = |id: u64| bundle.names.get(&id).cloned().unwrap_or_else(|| name.to_string());
    let mut pruned_depot_ids: Vec<String> = Vec::new();
    let mut pruned_manifest_pairs: Vec<(String, String)> = Vec::new();
    for section in ["AdditionalDepots", "DecryptionKeys", "ManifestIds"] {
        loop {
            let Some(header) = section_header_index(lines, section) else { break };
            let end = block_end(lines, header);
            let mut i = header + 1;
            let mut found = None;
            while i < end.min(lines.len()) {
                let comment = lines[i].split_once('#').map(|(_, c)| c.trim().to_string());
                let Some(key) = row_key(&lines[i]) else {
                    i += 1;
                    continue;
                };
                let Ok(id) = key.parse::<u64>() else {
                    i += 1;
                    continue;
                };
                if comment.as_deref() == Some(name) && !keep_depot_ids.contains(&id) {
                    found = Some((i, key));
                    break;
                }
                i += 1;
            }
            let Some((i, key)) = found else { break };
            if section == "ManifestIds"
                && let Some(value) = lines[i].trim_start().split_once(':').and_then(|(_, v)| v.split('#').next()).map(str::trim)
            {
                pruned_manifest_pairs.push((key.clone(), value.to_string()));
            }
            if section == "AdditionalDepots" {
                pruned_depot_ids.push(key);
            }
            lines.remove(i);
        }
    }

    let mut added = 0usize;
    if ensure_list_entry(lines, "AdditionalApps", appid, &entry_name(appid)) {
        added += 1;
    }
    if package_capable && ensure_list_entry(lines, "AdditionalPackageApps", appid, &entry_name(appid)) {
        added += 1;
    }
    ensure_scalar_yes(lines, "UseWhitelist");
    for a in real_apps {
        if ensure_list_entry(lines, "AppIds", *a, &entry_name(*a)) {
            added += 1;
        }
    }
    for depot in bundle.decryption_keys.keys() {
        if *depot != appid && ensure_list_entry(lines, "AdditionalDepots", *depot, &entry_name(*depot)) {
            added += 1;
        }
    }
    for (depot, key) in &bundle.decryption_keys {
        if ensure_map_entry(lines, "DecryptionKeys", *depot, &format!("\"{key}\" # {}", entry_name(*depot))) {
            added += 1;
        }
    }
    for (depot, manifest) in &bundle.manifest_ids {
        if ensure_map_entry(lines, "ManifestIds", *depot, &format!("{manifest} # {}", entry_name(*depot))) {
            added += 1;
        }
    }
    for (app, token) in &bundle.app_tokens {
        if ensure_map_entry(lines, "AppTokens", *app, &format!("{token} # {}", entry_name(*app))) {
            added += 1;
        }
    }
    for (dlc, dname) in &bundle.dlc_names {
        if ensure_dlc_entry(lines, appid, *dlc, dname) {
            added += 1;
        }
    }
    (added, pruned_depot_ids, pruned_manifest_pairs)
}

pub fn add_bundle_native(
    appid: u64,
    name: &str,
    lua_text: &str,
    manifest_files: &[PathBuf],
    steam_root: Option<&Path>,
    log: &mut crate::applog::AddLog,
) -> Result<String, String> {
    let paths = ensure_config_paths()?;
    for p in &paths {
        log.step(format!(
            "config.yaml resolved at {}{}",
            p.display(),
            if p.is_file() { "" } else { " (will create)" }
        ));
    }
    let bundle = parse_lua(lua_text);
    log.step(format!(
        "lua parsed: {} app id(s), {} decryption key(s), {} manifest id(s), {} token(s), {} dlc(s)",
        bundle.app_ids.len(),
        bundle.decryption_keys.len(),
        bundle.manifest_ids.len(),
        bundle.app_tokens.len(),
        bundle.dlc_names.len()
    ));
    if bundle.app_ids.is_empty() && bundle.decryption_keys.is_empty() {
        log.step("no addappid()/setdepotkey() calls found - aborting");
        return Err("no addappid()/setdepotkey() calls found in this bundle".to_string());
    }

    let depot_ids: std::collections::HashSet<u64> = bundle
        .manifest_ids
        .keys()
        .copied()
        .chain(bundle.decryption_keys.keys().copied().filter(|id| *id != appid))
        .collect();
    let real_apps: Vec<u64> = if bundle.app_ids.is_empty() {
        vec![appid]
    } else {
        bundle.app_ids.iter().copied().filter(|a| !depot_ids.contains(a) || *a == appid).collect()
    };

    let build_keys = steam_root.map(crate::sls_build::build_keys).unwrap_or_default();
    let package_capable = build_keys.contains(&"AdditionalPackageApps");
    log.step(format!(
        "SLSsteam build: {} (private keys detected: {})",
        if build_keys.is_empty() { "public / not found" } else { "private" },
        if build_keys.is_empty() { "none".to_string() } else { build_keys.join(", ") }
    ));

    let keep_depot_ids: std::collections::HashSet<u64> = bundle
        .decryption_keys
        .keys()
        .chain(bundle.manifest_ids.keys())
        .chain(real_apps.iter())
        .copied()
        .chain(std::iter::once(appid))
        .collect();

    let mut total_added = 0usize;
    let mut all_pruned_depots: Vec<String> = Vec::new();
    let mut all_pruned_manifests: Vec<(String, String)> = Vec::new();
    let mut pending_writes: Vec<(PathBuf, Vec<String>)> = Vec::new();

    for path in &paths {
        let mut lines = read_lines(path).map_err(|e| format!("couldn't read config.yaml: {e}"))?;
        let (file_added, pruned_depots, pruned_manifests) = apply_bundle_to_lines(
            &mut lines,
            appid,
            name,
            &bundle,
            &real_apps,
            &keep_depot_ids,
            package_capable,
        );
        let pruned_any = !pruned_depots.is_empty() || !pruned_manifests.is_empty();
        total_added += file_added;
        all_pruned_depots.extend(pruned_depots);
        all_pruned_manifests.extend(pruned_manifests);
        if file_added > 0 || pruned_any {
            pending_writes.push((path.clone(), lines));
        }
    }

    if !all_pruned_depots.is_empty() || !all_pruned_manifests.is_empty() {
        log.step(format!(
            "pruned {} stale depot row(s) no longer in this bundle fetch",
            all_pruned_depots.len().max(all_pruned_manifests.len())
        ));
        if let Some(root) = steam_root {
            if !all_pruned_depots.is_empty() {
                let _ = crate::vdf::remove_depot_keys(root, &all_pruned_depots);
            }
            for (depot, manifest) in &all_pruned_manifests {
                let filename = format!("{depot}_{manifest}.manifest");
                for dir in [root.join("depotcache"), root.join("config").join("depotcache")] {
                    let _ = fs::remove_file(dir.join(&filename));
                }
            }
        }
    }
    log.step(format!("ownership row for appid {appid} written to AdditionalApps"));
    if package_capable {
        log.step("also written to AdditionalPackageApps (build supports it)");
    }
    let added = total_added;
    log.step(format!("config.yaml: {added} new entr{} staged", if added == 1 { "y" } else { "ies" }));

    let mut copied = 0usize;
    if let Some(root) = steam_root {
        let canonical: Vec<(u64, u64, &PathBuf)> = manifest_files
            .iter()
            .filter_map(|src| src.file_name().and_then(|n| n.to_str()).and_then(parse_manifest_filename).map(|(d, m)| (d, m, src)))
            .collect();
        if !manifest_files.is_empty() {
            log.step(format!("{} of {} manifest file(s) matched <depot>_<manifest>.manifest", canonical.len(), manifest_files.len()));
        }
        for (depot, manifest, src) in &canonical {
            let canonical_name = format!("{depot}_{manifest}.manifest");
            let mut ok_once = false;
            for dir in [root.join("depotcache"), root.join("config").join("depotcache")] {
                if fs::create_dir_all(&dir).is_ok() && fs::copy(src, dir.join(&canonical_name)).is_ok() {
                    ok_once = true;
                }
            }
            if ok_once {
                copied += 1;
                log.step(format!("manifest copied -> {canonical_name}"));
            } else {
                log.step(format!("manifest copy FAILED: {canonical_name}"));
            }
        }

        let vdf_depots: Vec<(String, String)> = bundle.decryption_keys.iter().map(|(d, k)| (d.to_string(), k.clone())).collect();
        if !vdf_depots.is_empty() {
            match crate::vdf::inject_depot_keys(root, &vdf_depots) {
                Ok((injected, verified)) => {
                    log.step(format!("config.vdf: {injected} key(s) injected, {verified} verified on disk (of {})", vdf_depots.len()))
                }
                Err(e) => log.step(format!("config.vdf injection FAILED: {e}")),
            }
        }
    } else {
        log.step("no steam install path given - skipped manifest copy and config.vdf injection");
    }

    if added == 0 && copied == 0 && pending_writes.is_empty() {
        log.step("nothing new - already added");
        return Ok("Already added.".to_string());
    }
    for (path, lines) in &pending_writes {
        write_lines(path, lines).map_err(|e| format!("couldn't write config.yaml: {e}"))?;
    }
    log.step(format!("done: {added} config entries, {copied} manifest file(s)"));
    Ok(format!("Added ({added} config entries, {copied} manifest file(s))."))
}

/// Scans `<steam_root>\config\stplug-in\*.lua` and adds decryption keys +
/// manifest IDs (+ app entries) for any games not yet present in `config.yaml`
/// in a single batched pass.
pub fn sync_stplug_in_native(
    steam_root: &Path,
    cancel: &std::sync::atomic::AtomicBool,
    log: &mut crate::applog::AddLog,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<usize, String> {
    let plugin_dir = steam_root.join("config").join("stplug-in");
    if !plugin_dir.is_dir() {
        log.step(format!("stplug-in folder not found at {} - skipping", plugin_dir.display()));
        return Ok(0);
    }

    let mut lua_files: Vec<PathBuf> = fs::read_dir(&plugin_dir)
        .map_err(|e| format!("couldn't read {}: {e}", plugin_dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("lua"))
        })
        .collect();
    lua_files.sort();
    if lua_files.is_empty() {
        log.step("no .lua files in stplug-in - skipping");
        return Ok(0);
    }

    let paths = ensure_config_paths()?;
    let build_keys = crate::sls_build::build_keys(steam_root);
    let package_capable = build_keys.contains(&"AdditionalPackageApps");

    let mut file_lines: Vec<(PathBuf, Vec<String>, bool)> = Vec::with_capacity(paths.len());
    let mut existing_ids = std::collections::HashSet::new();
    for p in paths {
        let lines = read_lines(&p).map_err(|e| format!("couldn't read config.yaml: {e}"))?;
        for section in ["AdditionalApps", "AdditionalPackageApps", "AppIds"] {
            if let Some(h) = section_header_index(&lines, section) {
                let end = block_end(&lines, h);
                for l in &lines[h + 1..end.min(lines.len())] {
                    let t = l.trim_start();
                    if let Some(rest) = t.strip_prefix('-') {
                        if let Ok(id) = rest.trim().split('#').next().unwrap_or("").trim().parse::<u64>() {
                            existing_ids.insert(id);
                        }
                    }
                }
            }
        }
        file_lines.push((p, lines, false));
    }

    let total = lua_files.len();
    let mut synced_games = 0usize;
    let mut all_vdf_depots: Vec<(String, String)> = Vec::new();

    for (idx, lua_path) in lua_files.iter().enumerate() {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Installation cancelled.".to_string());
        }
        on_progress(idx + 1, total);

        let Ok(lua_text) = fs::read_to_string(lua_path) else {
            continue;
        };
        let bundle = parse_lua(&lua_text);
        if bundle.app_ids.is_empty() && bundle.decryption_keys.is_empty() {
            continue;
        }

        let stem_appid = lua_path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.trim().parse::<u64>().ok());
        let appid = stem_appid
            .or_else(|| bundle.app_ids.first().copied())
            .unwrap_or(0);
        if appid == 0 || existing_ids.contains(&appid) {
            continue;
        }

        let depot_ids: std::collections::HashSet<u64> = bundle
            .manifest_ids
            .keys()
            .copied()
            .chain(bundle.decryption_keys.keys().copied().filter(|id| *id != appid))
            .collect();
        let real_apps: Vec<u64> = if bundle.app_ids.is_empty() {
            vec![appid]
        } else {
            bundle
                .app_ids
                .iter()
                .copied()
                .filter(|a| !depot_ids.contains(a) || *a == appid)
                .collect()
        };
        let keep_depot_ids: std::collections::HashSet<u64> = bundle
            .decryption_keys
            .keys()
            .chain(bundle.manifest_ids.keys())
            .chain(real_apps.iter())
            .copied()
            .chain(std::iter::once(appid))
            .collect();

        let raw_name = bundle.names.get(&appid).cloned().unwrap_or_default();
        let game_name = resolve_real_game_name(appid, &raw_name, Some(steam_root));

        for (_, lines, dirty) in &mut file_lines {
            let (added, _, _) = apply_bundle_to_lines(
                lines,
                appid,
                &game_name,
                &bundle,
                &real_apps,
                &keep_depot_ids,
                package_capable,
            );
            if added > 0 {
                *dirty = true;
            }
        }
        for (d, k) in &bundle.decryption_keys {
            all_vdf_depots.push((d.to_string(), k.clone()));
        }
        existing_ids.insert(appid);
        synced_games += 1;
        log.step(format!(
            "stplug-in synced appid {appid} ({game_name}): {} key(s), {} manifest(s)",
            bundle.decryption_keys.len(),
            bundle.manifest_ids.len()
        ));
    }

    for (path, lines, dirty) in file_lines {
        if dirty {
            write_lines(&path, &lines).map_err(|e| format!("couldn't write config.yaml: {e}"))?;
        }
    }
    if !all_vdf_depots.is_empty() {
        match crate::vdf::inject_depot_keys(steam_root, &all_vdf_depots) {
            Ok((inj, ver)) => log.step(format!("stplug-in config.vdf: {inj} key(s) injected, {ver} verified")),
            Err(e) => log.step(format!("stplug-in config.vdf warning: {e}")),
        }
    }
    Ok(synced_games)
}

/// Processes manually dropped/selected `.zip`, `.lua`, and `.manifest` files
/// together: extracts `.zip` archives, parses every `.lua` file, writes entries
/// into `config.yaml`, copies `.manifest` files into Steam's `depotcache`, and
/// injects decryption keys into `config.vdf`.
pub fn add_manual_files_native(
    files: &[PathBuf],
    steam_root: Option<&Path>,
) -> Result<String, String> {
    let mut log = crate::applog::AddLog::for_task("manual add game");
    let work = std::env::temp_dir().join(format!(
        "steambro_manual_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&work);

    let mut lua_files: Vec<PathBuf> = Vec::new();
    let mut manifest_files: Vec<PathBuf> = Vec::new();

    for (idx, path) in files.iter().enumerate() {
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "zip" => {
                let sub = work.join(format!("zip_{idx}"));
                crate::sevenzip::extract_zip(path, &sub)?;
                lua_files.extend(crate::sevenzip::find_files_by_ext(&sub, "lua"));
                manifest_files.extend(crate::sevenzip::find_files_by_ext(&sub, "manifest"));
            }
            "lua" => lua_files.push(path.clone()),
            "manifest" => manifest_files.push(path.clone()),
            _ => {}
        }
    }

    if lua_files.is_empty() && manifest_files.is_empty() {
        let _ = fs::remove_dir_all(&work);
        return Err("No .lua, .manifest, or valid .zip game files found.".to_string());
    }

    let paths = ensure_config_paths()?;
    let build_keys = steam_root.map(crate::sls_build::build_keys).unwrap_or_default();
    let package_capable = build_keys.contains(&"AdditionalPackageApps");

    let mut file_lines: Vec<(PathBuf, Vec<String>, bool)> = Vec::with_capacity(paths.len());
    for p in paths {
        let lines = read_lines(&p).map_err(|e| format!("couldn't read config.yaml: {e}"))?;
        file_lines.push((p, lines, false));
    }

    let mut games_processed = 0usize;
    let mut total_entries = 0usize;
    let mut all_vdf_depots: Vec<(String, String)> = Vec::new();

    for lua_path in &lua_files {
        let Ok(lua_text) = fs::read_to_string(lua_path) else {
            continue;
        };
        let bundle = parse_lua(&lua_text);
        if bundle.app_ids.is_empty() && bundle.decryption_keys.is_empty() {
            continue;
        }
        let stem_appid = lua_path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.trim().parse::<u64>().ok());
        let appid = stem_appid
            .or_else(|| bundle.app_ids.first().copied())
            .unwrap_or(0);
        if appid == 0 {
            continue;
        }

        let depot_ids: std::collections::HashSet<u64> = bundle
            .manifest_ids
            .keys()
            .copied()
            .chain(bundle.decryption_keys.keys().copied().filter(|id| *id != appid))
            .collect();
        let real_apps: Vec<u64> = if bundle.app_ids.is_empty() {
            vec![appid]
        } else {
            bundle
                .app_ids
                .iter()
                .copied()
                .filter(|a| !depot_ids.contains(a) || *a == appid)
                .collect()
        };
        let keep_depot_ids: std::collections::HashSet<u64> = bundle
            .decryption_keys
            .keys()
            .chain(bundle.manifest_ids.keys())
            .chain(real_apps.iter())
            .copied()
            .chain(std::iter::once(appid))
            .collect();

        let raw_name = bundle.names.get(&appid).cloned().unwrap_or_default();
        let game_name = resolve_real_game_name(appid, &raw_name, steam_root);

        for (_, lines, dirty) in &mut file_lines {
            let (added, _, _) = apply_bundle_to_lines(
                lines,
                appid,
                &game_name,
                &bundle,
                &real_apps,
                &keep_depot_ids,
                package_capable,
            );
            total_entries += added;
            if added > 0 {
                *dirty = true;
            }
        }
        for (d, k) in &bundle.decryption_keys {
            all_vdf_depots.push((d.to_string(), k.clone()));
        }
        games_processed += 1;
        log.step(format!(
            "manual add appid {appid} ({game_name}): {} key(s), {} manifest(s)",
            bundle.decryption_keys.len(),
            bundle.manifest_ids.len()
        ));
    }

    for (path, lines, dirty) in file_lines {
        if dirty {
            write_lines(&path, &lines).map_err(|e| format!("couldn't write config.yaml: {e}"))?;
        }
    }

    let mut copied_manifests = 0usize;
    if let Some(root) = steam_root.filter(|r| r.is_dir()) {
        for src in &manifest_files {
            if let Some(fname) = src.file_name().and_then(|n| n.to_str()) {
                let target_name = if let Some((d, m)) = parse_manifest_filename(fname) {
                    format!("{d}_{m}.manifest")
                } else {
                    fname.to_string()
                };
                let mut ok_once = false;
                for dir in [root.join("depotcache"), root.join("config").join("depotcache")] {
                    if fs::create_dir_all(&dir).is_ok()
                        && fs::copy(src, dir.join(&target_name)).is_ok()
                    {
                        ok_once = true;
                    }
                }
                if ok_once {
                    copied_manifests += 1;
                }
            }
        }
        if !all_vdf_depots.is_empty() {
            let _ = crate::vdf::inject_depot_keys(root, &all_vdf_depots);
        }
    }

    let _ = fs::remove_dir_all(&work);
    log.flush();
    Ok(format!(
        "Processed {games_processed} Lua game(s) ({total_entries} new config entries, {copied_manifests} manifest(s))."
    ))
}

/// Resolves a human-readable Steam title for `appid` when the Lua file had no
/// `-- Game Name` comment: checks local `appmanifest_<appid>.acf` first, then
/// Steam Store's lightweight `appdetails?filters=basic` API.
pub fn resolve_real_game_name(appid: u64, candidate: &str, steam_root: Option<&Path>) -> String {
    let trimmed = candidate.trim();
    if !trimmed.is_empty() && !trimmed.starts_with("App ") {
        return trimmed.to_string();
    }
    if let Some(root) = steam_root {
        for apps_dir in collect_library_dirs(root) {
            let acf = apps_dir.join(format!("appmanifest_{appid}.acf"));
            if let Ok(text) = fs::read_to_string(acf)
                && let Some(n) = parse_acf_value(&text, "name")
                && !n.is_empty()
            {
                return n;
            }
        }
    }
    if let Some(n) = fetch_steam_store_name(appid) {
        return n;
    }
    format!("App {appid}")
}

fn fetch_steam_store_name(appid: u64) -> Option<String> {
    let url = format!("https://store.steampowered.com/api/appdetails?appids={appid}&filters=basic");
    let bytes = crate::http::get(&url, 6, 256 * 1024).ok()?;
    let json: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let entry = json.get(appid.to_string())?;
    if !entry.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    entry
        .get("data")
        .and_then(|d| d.get("name"))
        .and_then(|n| n.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Replaces `# App <id>` placeholder comments in `config.yaml` with real game
/// names for any resolved `(appid, name)` pairs.
pub fn update_config_game_names(resolved: &[(u64, String)]) {
    if resolved.is_empty() {
        return;
    }
    let map: std::collections::HashMap<u64, &str> = resolved
        .iter()
        .map(|(id, name)| (*id, name.as_str()))
        .collect();
    for path in find_all_config_paths() {
        let Ok(mut lines) = read_lines(&path) else { continue };
        let mut changed = false;
        for section in ["AdditionalApps", "AdditionalPackageApps"] {
            let Some(header) = section_header_index(&lines, section) else { continue };
            let slice_end = block_end(&lines, header).min(lines.len());
            for line in &mut lines[header + 1..slice_end] {
                let Some(rest) = line.trim_start().strip_prefix('-') else { continue };
                let mut parts = rest.splitn(2, '#');
                let id_str = parts.next().unwrap_or("").trim();
                let Ok(id) = id_str.parse::<u64>() else { continue };
                let comment = parts.next().map(str::trim).unwrap_or("");
                if (comment.is_empty() || comment.starts_with("App "))
                    && let Some(&real_name) = map.get(&id)
                {
                    *line = format!("  - {id} # {real_name}");
                    changed = true;
                }
            }
        }
        if changed {
            let _ = write_lines(&path, &lines);
        }
    }
}

fn remove_id_from_list(lines: &mut Vec<String>, section: &str, id: u64) -> u64 {
    let Some(header) = section_header_index(lines, section) else { return 0 };
    let end = block_end(lines, header);
    let needle = id.to_string();
    let mut removed = 0u64;
    let mut i = header + 1;
    while i < end.min(lines.len()) {
        let t = lines[i].trim_start();
        let is_match = t.strip_prefix('-').map(|rest| rest.trim().split('#').next().unwrap_or("").trim() == needle).unwrap_or(false)
            || t.starts_with(&format!("{needle}:"));
        if is_match {
            lines.remove(i);
            removed += 1;
            continue;
        }
        i += 1;
    }
    removed
}

/// The game's own display name, read back off whichever ownership-ish section still has a row
/// for `appid` - the same lookup paws' own `_name_for()` does. Needed before removing anything,
/// since once the appid's own rows are gone there's no way left to recognize which depot-keyed
/// rows (comment-tagged with this same name) belong to it.
fn resolved_name(lines: &[String], appid: u64) -> Option<String> {
    let needle = appid.to_string();
    for section in ["AppIds", "AdditionalApps", "AdditionalPackageApps"] {
        let Some(header) = section_header_index(lines, section) else { continue };
        let end = block_end(lines, header);
        for l in &lines[header + 1..end] {
            let Some(rest) = l.trim_start().strip_prefix('-') else { continue };
            let mut parts = rest.splitn(2, '#');
            if parts.next().unwrap_or("").trim() != needle {
                continue;
            }
            if let Some(name) = parts.next().map(str::trim).filter(|n| !n.is_empty()) {
                return Some(name.to_string());
            }
        }
    }
    None
}

/// The id a `- id # name` or `id: value # name` data row is keyed by, or `None` for a line that
/// isn't a data row (blank, a pure `#` comment, a section header).
fn row_key(line: &str) -> Option<String> {
    let t = line.trim_start();
    if let Some(rest) = t.strip_prefix('-') {
        return Some(rest.trim().split('#').next().unwrap_or("").trim().to_string());
    }
    if t.is_empty() || t.starts_with('#') {
        return None;
    }
    let (k, _) = t.split_once(':')?;
    let k = k.trim();
    (!k.is_empty()).then(|| k.to_string())
}

/// Every top-level `key:` section header in the document, in file order - used so the comment
/// sweep below covers every section that exists, including ones (like `AdditionalPackages`)
/// nobody remembered to hardcode into a list, instead of only the sections a past pass happened
/// to know about.
fn collect_section_names(lines: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for l in lines {
        if l.starts_with(' ') || l.starts_with('\t') {
            continue;
        }
        let trimmed = l.trim_end();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let name = if let Some(n) = trimmed.strip_suffix(':') {
            n
        } else if let Some((n, _)) = trimmed.split_once(": [") {
            n
        } else {
            continue;
        };
        if !name.is_empty() {
            out.push(name.to_string());
        }
    }
    out
}

/// Removes every row this appid could own, matching paws' own `games/remove.py::REMOVE_SECTIONS`
/// exactly: the game's own appid can turn up as the key in `DecryptionKeys`/`ManifestIds`/
/// `AppTokens`/`AdditionalDepots` too (`addappid(appid, flag, "key")` on a single-depot game), not
/// just in the ownership/whitelist sections. Rows with no appid of their own to match on - a
/// depot-keyed row for one of this game's *other* depots, a sibling/variant appid (demo, deluxe
/// edition, bonus content), or a package id in `AdditionalPackages` - are found instead by their
/// trailing comment matching either this game's resolved name or its bare appid, swept across
/// *every* section in the file rather than a hand-picked list, since a row commented `# <name>`
/// or `# <appid>` can turn up in a section nobody thought to list by hand (confirmed: a leftover
/// `AdditionalPackages` row with no code path removing it at all). A depot/package shared with
/// another still-added game keeps that other game's own name/appid as its comment, so it's never
/// touched here. When `steam_root` is given, also clears the matching `config.vdf` depot keys and
/// depotcache manifest files, same cleanup paws' own `apply_remove` does.
fn remove_game_from_lines(lines: &mut Vec<String>, appid: u64) -> (u64, Vec<String>, Vec<(String, String)>) {
    let name = resolved_name(lines, appid);
    let mut removed = 0u64;

    for section in [
        "AdditionalApps",
        "AdditionalPackageApps",
        "AppIds",
        "ManifestIds",
        "AppTokens",
        "FakeAppIds",
        "DepotBlacklist",
        "AdditionalDepots",
        "AdditionalPackages",
        "DecryptionKeys",
    ] {
        removed += remove_id_from_list(lines, section, appid);
    }

    if let Some(header) = section_header_index(lines, "DlcData") {
        let end = block_end(lines, header);
        let key = format!("{appid}:");
        if let Some(at) = lines[header + 1..end].iter().position(|l| l.trim_start() == key).map(|p| p + header + 1) {
            let mut child_end = at + 1;
            while child_end < end && lines[child_end].starts_with("    ") {
                child_end += 1;
            }
            lines.drain(at..child_end);
            removed += 1;
        }
    }

    let mut depot_ids: Vec<String> = Vec::new();
    let mut manifest_pairs: Vec<(String, String)> = Vec::new();
    let appid_str = appid.to_string();
    let matches_comment = |c: &str| c == appid_str.as_str() || name.as_deref() == Some(c);
    for section in collect_section_names(lines) {
        if section == "DlcData" {
            continue; // nested per-appid structure, already handled above by exact key match
        }
        let is_depot_section = matches!(section.as_str(), "DecryptionKeys" | "ManifestIds" | "AdditionalDepots");
        loop {
            let Some(header) = section_header_index(lines, &section) else { break };
            let end = block_end(lines, header);
            let mut i = header + 1;
            let mut found = None;
            while i < end.min(lines.len()) {
                let comment = lines[i].split_once('#').map(|(_, c)| c.trim().to_string());
                if comment.as_deref().is_some_and(&matches_comment) {
                    found = Some(i);
                    break;
                }
                i += 1;
            }
            let Some(i) = found else { break };
            if is_depot_section
                && let Some(key) = row_key(&lines[i])
            {
                if section == "ManifestIds"
                    && let Some(value) = lines[i].trim_start().split_once(':').and_then(|(_, v)| v.split('#').next()).map(str::trim)
                {
                    manifest_pairs.push((key.clone(), value.to_string()));
                }
                depot_ids.push(key);
            }
            lines.remove(i);
            removed += 1;
        }
    }

    (removed, depot_ids, manifest_pairs)
}

pub fn remove_game_native(appid: u64, steam_root: Option<&Path>) -> Result<u64, String> {
    let paths = find_all_config_paths();
    if paths.is_empty() {
        return Err("SLSsteam config.yaml not found".to_string());
    }

    let mut total_removed = 0u64;
    let mut all_depots: Vec<String> = Vec::new();
    let mut all_manifests: Vec<(String, String)> = Vec::new();

    for path in paths {
        let mut lines = read_lines(&path).map_err(|e| format!("couldn't read config.yaml: {e}"))?;
        let (removed, depots, manifests) = remove_game_from_lines(&mut lines, appid);
        if removed > 0 {
            write_lines(&path, &lines).map_err(|e| format!("couldn't write config.yaml: {e}"))?;
            total_removed += removed;
            all_depots.extend(depots);
            all_manifests.extend(manifests);
        }
    }

    if total_removed == 0 {
        return Ok(0);
    }

    if let Some(root) = steam_root {
        if !all_depots.is_empty() {
            let _ = crate::vdf::remove_depot_keys(root, &all_depots);
        }
        for (depot, manifest) in &all_manifests {
            let filename = format!("{depot}_{manifest}.manifest");
            for dir in [root.join("depotcache"), root.join("config").join("depotcache")] {
                let _ = fs::remove_file(dir.join(&filename));
            }
        }
    }

    Ok(total_removed)
}

/// Sweeps every game's config at once for the same orphan-row pattern `add_bundle_native` now
/// prunes per-game on every future re-add: an `AdditionalDepots` or `ManifestIds` row for a depot
/// that has no matching `DecryptionKeys` entry at all - Steam still tries to download it (it's in
/// the config Steam reads) but can never decrypt it, surfacing as "Content is encrypted"/"Missing
/// decryption key" in the download queue. Rows added before the prune fix existed need a one-time
/// sweep; this is that sweep, exposed as a Settings button since it covers every game in one pass
/// rather than only the one being re-added right now.
fn fix_content_encrypted_in_lines(lines: &mut Vec<String>) -> (usize, Vec<String>, Vec<(String, String)>) {
    let dk_ids: std::collections::HashSet<u64> = section_header_index(lines, "DecryptionKeys")
        .map(|header| {
            let end = block_end(lines, header);
            lines[header + 1..end].iter().filter_map(|l| row_key(l)).filter_map(|k| k.parse().ok()).collect()
        })
        .unwrap_or_default();

    let mut removed = 0usize;
    let mut depot_ids: Vec<String> = Vec::new();
    let mut manifest_pairs: Vec<(String, String)> = Vec::new();

    for section in ["AdditionalDepots", "ManifestIds"] {
        loop {
            let Some(header) = section_header_index(lines, section) else { break };
            let end = block_end(lines, header);
            let mut i = header + 1;
            let mut found = None;
            while i < end.min(lines.len()) {
                if let Some(key) = row_key(&lines[i])
                    && let Ok(id) = key.parse::<u64>()
                    && !dk_ids.contains(&id)
                {
                    found = Some((i, key));
                    break;
                }
                i += 1;
            }
            let Some((i, key)) = found else { break };
            if section == "ManifestIds"
                && let Some(value) = lines[i].trim_start().split_once(':').and_then(|(_, v)| v.split('#').next()).map(str::trim)
            {
                manifest_pairs.push((key.clone(), value.to_string()));
            }
            if section == "AdditionalDepots" {
                depot_ids.push(key);
            }
            lines.remove(i);
            removed += 1;
        }
    }

    (removed, depot_ids, manifest_pairs)
}

pub fn fix_content_encrypted_all(steam_root: Option<&Path>) -> Result<usize, String> {
    let paths = find_all_config_paths();
    if paths.is_empty() {
        return Err("SLSsteam config.yaml not found".to_string());
    }

    let mut total_removed = 0usize;
    let mut all_depots: Vec<String> = Vec::new();
    let mut all_manifests: Vec<(String, String)> = Vec::new();

    for path in paths {
        let mut lines = read_lines(&path).map_err(|e| format!("couldn't read config.yaml: {e}"))?;
        let (removed, depots, manifests) = fix_content_encrypted_in_lines(&mut lines);
        if removed > 0 {
            write_lines(&path, &lines).map_err(|e| format!("couldn't write config.yaml: {e}"))?;
            total_removed += removed;
            all_depots.extend(depots);
            all_manifests.extend(manifests);
        }
    }

    if total_removed == 0 {
        return Ok(0);
    }

    if let Some(root) = steam_root {
        if !all_depots.is_empty() {
            let _ = crate::vdf::remove_depot_keys(root, &all_depots);
        }
        for (depot, manifest) in &all_manifests {
            let filename = format!("{depot}_{manifest}.manifest");
            for dir in [root.join("depotcache"), root.join("config").join("depotcache")] {
                let _ = fs::remove_file(dir.join(&filename));
            }
        }
    }

    Ok(total_removed)
}

pub fn has_game_native(appid: u64) -> Option<bool> {
    let path = find_config_path()?;
    let lines = read_lines(&path).ok()?;
    for section in ["AdditionalApps", "AppIds"] {
        if let Some(header) = section_header_index(&lines, section) {
            let end = block_end(&lines, header);
            let needle = appid.to_string();
            for l in &lines[header + 1..end] {
                if let Some(rest) = l.trim_start().strip_prefix('-') {
                    if rest.trim().split('#').next().unwrap_or("").trim() == needle {
                        return Some(true);
                    }
                }
            }
        }
    }
    Some(false)
}

#[derive(Clone, Debug)]
pub struct LibraryGame {
    pub appid: u64,
    pub name: String,
    pub in_config: bool,
    pub installed: bool,
    pub size_on_disk: u64,
    pub last_updated: u64,
    pub hero_url: String,
    pub poster_url: String,
    pub header_url: String,
}

impl LibraryGame {
    fn new(appid: u64, name: String) -> Self {
        let base = format!("{}/{appid}", crate::steam::CDN);
        Self {
            appid,
            name,
            in_config: false,
            installed: false,
            size_on_disk: 0,
            last_updated: 0,
            hero_url: format!("{base}/library_hero.jpg"),
            poster_url: format!("{base}/library_600x900.jpg"),
            header_url: format!("{base}/header.jpg"),
        }
    }
}

pub fn format_disk_size(bytes: u64) -> String {
    if bytes == 0 {
        return "—".to_string();
    }
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else {
        let mb = bytes as f64 / (1024.0 * 1024.0);
        format!("{mb:.0} MB")
    }
}

fn parse_acf_value(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    for line in text.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix(&needle) else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('"') else {
            continue;
        };
        let end = rest.find('"')?;
        return Some(rest[..end].to_string());
    }
    None
}

fn collect_library_dirs(steam_root: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let main_apps = steam_root.join("steamapps");
    if main_apps.is_dir() {
        dirs.push(main_apps.clone());
    }
    let vdf_path = main_apps.join("libraryfolders.vdf");
    if let Ok(text) = fs::read_to_string(&vdf_path) {
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("\"path\"") {
                let rest = rest.trim_start();
                if let Some(rest) = rest.strip_prefix('"') {
                    if let Some(end) = rest.find('"') {
                        let raw = rest[..end].replace("\\\\", "\\");
                        let apps_dir = PathBuf::from(raw).join("steamapps");
                        if apps_dir.is_dir() && !dirs.iter().any(|d| d == &apps_dir) {
                            dirs.push(apps_dir);
                        }
                    }
                }
            }
        }
    }
    dirs
}

/// Loads the merged local Steam library: games listed in `config.yaml`
/// (`AdditionalApps`/`AdditionalPackageApps`) and games installed on disk
/// (`steamapps/appmanifest_*.acf` across all `libraryfolders.vdf` paths).
pub fn load_library(steam_root: &Path) -> Vec<LibraryGame> {
    let mut map: BTreeMap<u64, LibraryGame> = BTreeMap::new();

    if let Some(path) = find_config_path() {
        if let Ok(lines) = read_lines(&path) {
            for section in ["AdditionalApps", "AdditionalPackageApps"] {
                let Some(header) = section_header_index(&lines, section) else {
                    continue;
                };
                let end = block_end(&lines, header);
                for l in &lines[header + 1..end] {
                    let Some(rest) = l.trim_start().strip_prefix('-') else {
                        continue;
                    };
                    let mut parts = rest.splitn(2, '#');
                    let id_str = parts.next().unwrap_or("").trim();
                    let Ok(appid) = id_str.parse::<u64>() else {
                        continue;
                    };
                    if appid == 0 {
                        continue;
                    }
                    let comment = parts.next().map(str::trim).unwrap_or("");
                    let name = if !comment.is_empty() {
                        comment.to_string()
                    } else {
                        format!("App {appid}")
                    };
                    let entry = map.entry(appid).or_insert_with(|| LibraryGame::new(appid, name.clone()));
                    entry.in_config = true;
                    if entry.name.starts_with("App ") && !comment.is_empty() {
                        entry.name = name;
                    }
                }
            }
        }
    }

    for apps_dir in collect_library_dirs(steam_root) {
        let Ok(rd) = fs::read_dir(&apps_dir) else {
            continue;
        };
        for item in rd.flatten() {
            let fname = item.file_name();
            let fname_s = fname.to_string_lossy();
            if !(fname_s.starts_with("appmanifest_") && fname_s.ends_with(".acf")) {
                continue;
            }
            let Ok(text) = fs::read_to_string(item.path()) else {
                continue;
            };
            let Some(appid) = parse_acf_value(&text, "appid").and_then(|s| s.parse::<u64>().ok()) else {
                continue;
            };
            // Skip Steamworks Common Redistributables (228980)
            if appid == 0 || appid == 228980 {
                continue;
            }
            let name = parse_acf_value(&text, "name")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("App {appid}"));
            let size = parse_acf_value(&text, "SizeOnDisk")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let last_updated = parse_acf_value(&text, "LastUpdated")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let entry = map.entry(appid).or_insert_with(|| LibraryGame::new(appid, name.clone()));
            entry.installed = true;
            entry.size_on_disk = entry.size_on_disk.max(size);
            entry.last_updated = entry.last_updated.max(last_updated);
            if !name.starts_with("App ") {
                entry.name = name;
            }
        }
    }

    let mut games: Vec<LibraryGame> = map.into_values().collect();
    games.sort_by(|a, b| {
        b.installed
            .cmp(&a.installed)
            .then_with(|| b.last_updated.cmp(&a.last_updated))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    games
}

pub fn launch_steam_uri(uri: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", uri])
            .creation_flags(0x0800_0000)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("couldn't launch {uri}: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = uri;
        Err("launching Steam URIs is only supported on Windows".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_filename_parses_depot_and_manifest_id() {
        assert_eq!(parse_manifest_filename("1234_5678.manifest"), Some((1234, 5678)));
        assert_eq!(parse_manifest_filename("manifest_12_34.manifest"), Some((12, 34)));
        assert_eq!(parse_manifest_filename("some_game_99_100.manifest"), Some((99, 100)));
        assert_eq!(parse_manifest_filename("MANIFEST_12_34.MANIFEST"), Some((12, 34)));
        assert_eq!(parse_manifest_filename("notamanifest.txt"), None);
        assert_eq!(parse_manifest_filename("nodigits.manifest"), None);
        assert_eq!(parse_manifest_filename("620.manifest"), None);
    }

    #[test]
    fn comment_extraction_matches_lua_py_window() {
        let text = "addappid(620) -- Half-Life\naddappid(621)\n";
        let close = text.find(')').unwrap();
        assert_eq!(extract_comment(text, close + 1), "Half-Life");
        let close2 = text[close + 1..].find(')').unwrap() + close + 1;
        assert_eq!(extract_comment(text, close2 + 1), "");
    }

    #[test]
    fn lua_parse_captures_per_entry_names() {
        let bundle = parse_lua("addappid(620, 0, \"abc123\") -- Half-Life\nsetdepotkey(621, \"0123456789abcdef0123456789abcdef\") -- Half-Life depot\n");
        assert_eq!(bundle.names.get(&620).map(String::as_str), Some("Half-Life"));
        assert!(bundle.decryption_keys.contains_key(&621));
    }

    #[test]
    fn ownership_write_only_touches_single_appid() {
        let mut lines: Vec<String> = Vec::new();
        assert!(ensure_list_entry(&mut lines, "AdditionalApps", 620, "Half-Life"));
        assert!(!ensure_list_entry(&mut lines, "AdditionalApps", 620, "Half-Life"));
        assert!(ensure_list_entry(&mut lines, "AppIds", 621, "Half-Life depot app"));
        assert_eq!(lines.iter().filter(|l| l.contains("620")).count(), 1);
    }

    #[test]
    fn fake_app_ids_add_update_resolve_and_remove() {
        let mut lines: Vec<String> = vec![
            "AdditionalApps:".into(),
            "  - 3097560 # Liar's Bar".into(),
            "FakeAppIds:".into(),
            "  3097560: 480".into(),
        ];

        let parsed = parse_fake_app_ids_from_lines(&lines);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].app_id, 3097560);
        assert_eq!(parsed[0].fake_app_id, 480);
        assert_eq!(parsed[0].comment.as_deref(), Some("Liar's Bar"));

        // Add global wildcard entry (0 -> 480)
        assert!(set_fake_app_id_in_lines(&mut lines, 0, 480, Some("All unowned")));
        assert!(!set_fake_app_id_in_lines(&mut lines, 0, 480, Some("All unowned")));

        // Update existing entry preserving comment when none supplied
        assert!(set_fake_app_id_in_lines(&mut lines, 0, 730, None));
        let parsed = parse_fake_app_ids_from_lines(&lines);
        let zero = parsed.iter().find(|e| e.app_id == 0).unwrap();
        assert_eq!(zero.fake_app_id, 730);
        assert_eq!(zero.comment.as_deref(), Some("All unowned"));

        // Remove entry
        assert!(remove_fake_app_id_in_lines(&mut lines, 0));
        assert!(!remove_fake_app_id_in_lines(&mut lines, 0));
        assert_eq!(parse_fake_app_ids_from_lines(&lines).len(), 1);
    }
}
