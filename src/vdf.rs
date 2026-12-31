use std::path::{Path, PathBuf};

/// Mirrors paws' `steam/vdf.py` byte-for-byte: Steam's own depot downloader reads
/// `config.vdf`'s `depots/<id>/DecryptionKey` directly, independently of whatever SLSsteam's
/// `KeyCache::sync()` does with config.yaml's own `DecryptionKeys` section on its own schedule -
/// so an add that skips this never actually lets Steam decrypt the depot, no matter how correct
/// config.yaml is.
pub fn config_vdf_path(steam_root: &Path) -> Option<PathBuf> {
    let p = steam_root.join("config").join("config.vdf");
    p.is_file().then_some(p)
}

fn detect_indent(text: &str, position: usize) -> String {
    let line_start = text[..position].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let prefix = &text[line_start..position];
    let tabs: String = prefix.chars().take_while(|&c| c == '\t').collect();
    if tabs.is_empty() { "\t".to_string() } else { tabs }
}

fn find_quoted(content: &str, from: usize, needle: &str) -> Option<usize> {
    content[from..].find(needle).map(|i| from + i)
}

/// First `"<depot_id>"` (optional whitespace) `{` in `content`, returning the offset right after
/// that opening brace - same anchor paws' own regex `"{depot}"\s*\{` lands on.
fn find_depot_open(content: &str, depot_id: &str) -> Option<usize> {
    let needle = format!("\"{depot_id}\"");
    let bytes = content.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = find_quoted(content, start, &needle) {
        let mut i = pos + needle.len();
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'{' {
            return Some(i + 1);
        }
        start = pos + needle.len();
    }
    None
}

/// Walks forward from right after a block's opening brace to the offset right after its matching
/// closing brace (depth-counted, so nested blocks inside don't end it early).
fn block_end_after(content: &str, open_end: usize) -> Option<usize> {
    let bytes = content.as_bytes();
    let mut depth = 0i32;
    let mut i = open_end;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => {
                if depth == 0 {
                    return Some(i + 1);
                }
                depth -= 1;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn find_ci(content: &str, from: usize, pattern: &str) -> Option<usize> {
    let hay = content[from..].to_ascii_lowercase();
    hay.find(&pattern.to_ascii_lowercase()).map(|i| from + i)
}

/// `"Software"{"Valve"{"Steam"{` (whitespace-tolerant, case-insensitive) - the block every fresh
/// config.vdf has, and the anchor a brand new `depots` section has to go right after.
fn find_steam_block_end(content: &str) -> Option<usize> {
    let bytes = content.as_bytes();
    let mut i = 0usize;
    for name in ["software", "valve", "steam"] {
        let quoted = format!("\"{name}\"");
        let pos = find_ci(content, i, &quoted)?;
        i = pos + quoted.len();
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'{' {
            return None;
        }
        i += 1;
    }
    Some(i)
}

fn make_depot_block(depot_id: &str, key_hash: &str, vdf: &str) -> String {
    let indent = find_first_depot_indent(vdf).unwrap_or_else(|| "\t".repeat(5));
    format!("{indent}\"{depot_id}\"\n{indent}{{\n{indent}\t\"DecryptionKey\"\t\t\"{key_hash}\"\n{indent}}}")
}

/// Same heuristic as paws' `_make_depot_block`: find any existing `\t+"<digits>"\s*\{` anywhere
/// in the file to match the ambient indent depth real depot blocks sit at.
fn find_first_depot_indent(vdf: &str) -> Option<String> {
    let bytes = vdf.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i;
            let mut j = i + 1;
            let mut all_digit = j < bytes.len();
            while j < bytes.len() && bytes[j] != b'"' {
                if !bytes[j].is_ascii_digit() {
                    all_digit = false;
                }
                j += 1;
            }
            if all_digit && j < bytes.len() && j > start + 1 {
                let mut k = j + 1;
                while k < bytes.len() && (bytes[k] as char).is_whitespace() {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b'{' {
                    let line_start = vdf[..start].rfind('\n').map(|x| x + 1).unwrap_or(0);
                    let indent: String = vdf[line_start..start].chars().take_while(|&c| c == '\t').collect();
                    if !indent.is_empty() {
                        return Some(indent);
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn with_depots_section(content: &str, block: &str) -> Result<String, String> {
    let end = find_steam_block_end(content).ok_or_else(|| "config.vdf has no Software > Valve > Steam section to put the keys in".to_string())?;
    let indent = detect_indent(content, end) + "\t";
    let section = format!("\n{indent}\"depots\"\n{indent}{{\n{block}\n{indent}}}");
    Ok(format!("{}{}{}", &content[..end], section, &content[end..]))
}

fn merge_depot_keys(content: &str, depots: &[(String, String)]) -> Result<(String, usize), String> {
    let mut content = content.to_string();
    let mut injected = 0usize;
    for (depot_id, key_hash) in depots {
        if let Some(open_end) = find_depot_open(&content, depot_id) {
            let block_end = block_end_after(&content, open_end).unwrap_or(open_end);
            let block = &content[open_end..block_end];
            if block.contains("\"DecryptionKey\"") {
                continue;
            }
            let indent = detect_indent(&content, open_end) + "\t";
            let line = format!("\n{indent}\"DecryptionKey\"\t\t\"{key_hash}\"");
            content.insert_str(open_end, &line);
            injected += 1;
        } else {
            let block = make_depot_block(depot_id, key_hash, &content);
            if let Some(section_pos) = find_depots_section_open(&content) {
                content.insert_str(section_pos, &format!("\n{block}"));
            } else {
                content = with_depots_section(&content, &block)?;
            }
            injected += 1;
        }
    }
    Ok((content, injected))
}

fn find_depots_section_open(content: &str) -> Option<usize> {
    let pos = find_ci(content, 0, "\"depots\"")?;
    let bytes = content.as_bytes();
    let mut i = pos + "\"depots\"".len();
    while i < bytes.len() && (bytes[i] as char).is_whitespace() {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'{' {
        Some(i + 1)
    } else {
        None
    }
}

fn count_verified(content: &str, depots: &[(String, String)]) -> usize {
    let mut verified = 0usize;
    for (depot_id, _) in depots {
        let needle = format!("\"{depot_id}\"");
        if let Some(i) = content.find(&needle) {
            let window = &content[i..(i + 250).min(content.len())];
            if window.contains("DecryptionKey") {
                verified += 1;
            }
        }
    }
    verified
}

fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    let tmp = path.with_extension("paws_tmp");
    std::fs::write(&tmp, content).map_err(|e| format!("couldn't write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("couldn't replace {}: {e}", path.display()))
}

/// Injects every `(depot_id, key_hash)` pair straight into Steam's own `config.vdf`, same
/// regex-and-splice algorithm `steam/vdf.py::inject_depot_keys` uses, including its re-read/
/// re-merge/re-write retry loop for when Steam itself races the write by saving the file on exit.
pub fn inject_depot_keys(steam_root: &Path, depots: &[(String, String)]) -> Result<(usize, usize), String> {
    if depots.is_empty() {
        return Ok((0, 0));
    }
    let path = config_vdf_path(steam_root).ok_or_else(|| "no config.vdf, steam not found".to_string())?;
    let mut content = std::fs::read_to_string(&path).map_err(|e| format!("couldn't read config.vdf: {e}"))?;
    if content.is_empty() {
        return Err("config.vdf is empty".to_string());
    }

    let (merged, mut injected) = merge_depot_keys(&content, depots)?;
    atomic_write(&path, &merged)?;
    content = merged;

    let mut verified = count_verified(&content, depots);
    for _ in 0..2 {
        if verified > 0 {
            break;
        }
        content = std::fs::read_to_string(&path).map_err(|e| format!("couldn't read config.vdf: {e}"))?;
        let (merged, inj) = merge_depot_keys(&content, depots)?;
        if inj == 0 {
            break;
        }
        injected = inj;
        atomic_write(&path, &merged)?;
        content = merged;
        verified = count_verified(&content, depots);
    }
    Ok((injected, verified))
}

/// Finds a depot's whole `"<id>" { ... }` block, start offset back at the line it begins on so
/// the removed span doesn't leave a blank line behind - mirrors `steam/vdf.py::_find_block`.
fn find_whole_block(content: &str, depot_id: &str) -> Option<(usize, usize)> {
    let needle = format!("\"{depot_id}\"");
    let bytes = content.as_bytes();
    let mut search_from = 0usize;
    loop {
        let match_pos = find_quoted(content, search_from, &needle)?;
        let mut i = match_pos + needle.len();
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'{' {
            search_from = match_pos + needle.len();
            continue;
        }
        let open_end = i + 1;
        let mut depth = 0i32;
        let mut j = open_end;
        while j < bytes.len() {
            match bytes[j] {
                b'{' => depth += 1,
                b'}' => {
                    if depth == 0 {
                        let start = content[..match_pos].rfind('\n').map(|x| x + 1).unwrap_or(0);
                        return Some((start, j + 1));
                    }
                    depth -= 1;
                }
                _ => {}
            }
            j += 1;
        }
        return None;
    }
}

/// Removes each depot's whole block from `config.vdf` - same job `steam/vdf.py::remove_depot_keys`
/// does when a game is removed, so a cleared-out game stops leaving stale decryption keys behind
/// for depot ids nothing else references.
pub fn remove_depot_keys(steam_root: &Path, depot_ids: &[String]) -> Result<Vec<String>, String> {
    if depot_ids.is_empty() {
        return Ok(Vec::new());
    }
    let path = config_vdf_path(steam_root).ok_or_else(|| "no config.vdf, steam not found".to_string())?;
    let mut content = std::fs::read_to_string(&path).map_err(|e| format!("couldn't read config.vdf: {e}"))?;
    let mut removed = Vec::new();
    for depot_id in depot_ids {
        if let Some((start, end)) = find_whole_block(&content, depot_id) {
            content = format!("{}{}", &content[..start], &content[end..]);
            removed.push(depot_id.clone());
        }
    }
    if !removed.is_empty() {
        atomic_write(&path, &content)?;
    }
    Ok(removed)
}

fn is_valid_depot_key(hex: &str) -> bool {
    let bytes = hex.as_bytes();
    if bytes.len() != 64 || !bytes.iter().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let mut seen = [false; 256];
    let mut unique_bytes = 0usize;
    for pair in bytes.chunks_exact(2) {
        let hi = (pair[0] as char).to_digit(16).unwrap_or(0) as u8;
        let lo = (pair[1] as char).to_digit(16).unwrap_or(0) as u8;
        let idx = ((hi << 4) | lo) as usize;
        if !seen[idx] {
            seen[idx] = true;
            unique_bytes += 1;
        }
    }
    if unique_bytes < 20 {
        return false;
    }
    for period in [2usize, 4, 8, 16] {
        if bytes.chunks(period).all(|c| c == &bytes[..period]) {
            return false;
        }
    }
    let mut seq = 0usize;
    for w in bytes.windows(2) {
        let a = (w[0] as char).to_digit(16).unwrap_or(0);
        let b = (w[1] as char).to_digit(16).unwrap_or(0);
        if (a + 1) % 16 == b || (b + 1) % 16 == a {
            seq += 1;
        }
    }
    seq <= 24
}

/// Extracts `(depot_id, decryption_key)` pairs from `config.vdf`'s `"depots"` section.
/// Only reads inside `"depots" { ... }` so account/cache sections are never touched.
pub fn extract_depot_keys(steam_root: &Path) -> Result<Vec<(String, String)>, String> {
    let path = config_vdf_path(steam_root)
        .ok_or_else(|| "Steam config.vdf not found.".to_string())?;
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("Couldn't read config.vdf: {e}"))?;
    Ok(parse_depot_keys(&content))
}

fn parse_quoted_at(content: &str, pos: usize) -> Option<(String, usize)> {
    let bytes = content.as_bytes();
    if bytes.get(pos) != Some(&b'"') {
        return None;
    }
    let mut i = pos + 1;
    let mut out = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if i + 1 < bytes.len() => {
                out.push(bytes[i + 1] as char);
                i += 2;
            }
            b'"' => return Some((out, i + 1)),
            _ => {
                let ch = content[i..].chars().next()?;
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    None
}

fn extract_decryption_key_in_block(block: &str) -> Option<String> {
    let bytes = block.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            if let Some((key, after_key)) = parse_quoted_at(block, i) {
                let mut j = after_key;
                while j < bytes.len() && (bytes[j] as char).is_whitespace() {
                    j += 1;
                }
                if key.eq_ignore_ascii_case("DecryptionKey") {
                    if let Some((val, _)) = parse_quoted_at(block, j) {
                        let trimmed = val.trim();
                        if !trimmed.is_empty() {
                            return Some(trimmed.to_string());
                        }
                    }
                }
                i = after_key;
                continue;
            }
        }
        i += 1;
    }
    None
}

pub fn parse_depot_keys(content: &str) -> Vec<(String, String)> {
    let Some(depots_open) = find_depots_section_open(content) else {
        return Vec::new();
    };
    let depots_end = block_end_after(content, depots_open).unwrap_or(content.len());
    let bytes = content.as_bytes();
    let mut i = depots_open;
    let mut out: Vec<(String, String)> = Vec::new();

    while i < depots_end {
        if bytes[i] == b'"' {
            if let Some((name, after_name)) = parse_quoted_at(content, i) {
                let mut j = after_name;
                while j < depots_end && (bytes[j] as char).is_whitespace() {
                    j += 1;
                }
                if j < depots_end && bytes[j] == b'{' {
                    let block_open = j + 1;
                    let block_end = block_end_after(content, block_open).unwrap_or(depots_end).min(depots_end);
                    if !name.is_empty()
                        && name.len() <= 10
                        && !name.starts_with('0')
                        && name.bytes().all(|b| b.is_ascii_digit())
                    {
                        if let Some(dec_key) = extract_decryption_key_in_block(&content[block_open..block_end]) {
                            let lower = dec_key.trim().to_ascii_lowercase();
                            if is_valid_depot_key(&lower) {
                                out.push((name, lower));
                            }
                        }
                    }
                    i = block_end;
                    continue;
                }
                i = after_name;
                continue;
            }
        }
        i += 1;
    }

    out.sort_by(|a, b| match (a.0.parse::<u64>(), b.0.parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        _ => a.0.cmp(&b.0),
    });
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKELETON: &str = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t}\n\t\t}\n\t}\n}\n";

    #[test]
    fn injects_into_fresh_file_with_no_depots_section() {
        let depots = vec![("620".to_string(), "abc123".to_string())];
        let (merged, injected) = merge_depot_keys(SKELETON, &depots).unwrap();
        assert_eq!(injected, 1);
        assert!(merged.contains("\"depots\""));
        assert!(merged.contains("\"620\""));
        assert!(merged.contains("\"DecryptionKey\"\t\t\"abc123\""));
    }

    #[test]
    fn injects_into_existing_depot_block_without_key() {
        let vdf = format!("{}\n\"depots\"\n{{\n\t\"620\"\n\t{{\n\t\t\"name\"\t\t\"test\"\n\t}}\n}}\n", SKELETON.trim_end());
        let depots = vec![("620".to_string(), "deadbeef".to_string())];
        let (merged, injected) = merge_depot_keys(&vdf, &depots).unwrap();
        assert_eq!(injected, 1);
        assert!(merged.contains("\"DecryptionKey\"\t\t\"deadbeef\""));
    }

    #[test]
    fn skips_a_depot_that_already_has_a_key() {
        let vdf = "\"depots\"\n{\n\t\"620\"\n\t{\n\t\t\"DecryptionKey\"\t\t\"existing\"\n\t}\n}\n";
        let depots = vec![("620".to_string(), "new".to_string())];
        let (merged, injected) = merge_depot_keys(vdf, &depots).unwrap();
        assert_eq!(injected, 0);
        assert!(merged.contains("\"existing\""));
        assert!(!merged.contains("\"new\""));
    }

    #[test]
    fn full_inject_round_trip_through_a_real_file() {
        let dir = std::env::temp_dir().join(format!("steambro_vdf_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(dir.join("config").join("config.vdf"), SKELETON).unwrap();
        let depots = vec![("620".to_string(), "abc123".to_string())];
        let (injected, verified) = inject_depot_keys(&dir, &depots).unwrap();
        assert_eq!(injected, 1);
        assert_eq!(verified, 1);
        let on_disk = std::fs::read_to_string(dir.join("config").join("config.vdf")).unwrap();
        assert!(on_disk.contains("\"DecryptionKey\"\t\t\"abc123\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_only_depots_decryption_keys() {
        let key_400 = "4b7f92c1e805a3d46619f028cb73e51ad904287bc56f123e8a4d709b2c6ef315";
        let key_620 = "91e4c07a2d58f3b6147e8920a5c3d6f8b20417e963a8d5f1c0472b8e59d3a60f";
        let vdf = format!(
            "\"InstallConfigStore\"\n{{\n\
            \t\"Software\"\n\t{{\n\t\t\"Valve\"\n\t\t{{\n\t\t\t\"Steam\"\n\t\t\t{{\n\
            \t\t\t\t\"ConnectCache\"\n\t\t\t\t{{\n\t\t\t\t\t\"123\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"DecryptionKey\"\t\t\"{key_620}\"\n\t\t\t\t\t}}\n\t\t\t\t}}\n\
            \t\t\t\t\"depots\"\n\t\t\t\t{{\n\
            \t\t\t\t\t\"620\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"DecryptionKey\"\t\t\"{key_620}\"\n\t\t\t\t\t}}\n\
            \t\t\t\t\t\"400\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"DecryptionKey\"\t\t\"{}\"\n\t\t\t\t\t}}\n\
            \t\t\t\t\t\"999\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"DecryptionKey\"\t\t\"not_a_hex_key_value\"\n\t\t\t\t\t}}\n\
            \t\t\t\t\t\"888\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"DecryptionKey\"\t\t\"deadbeefdeadbeef\"\n\t\t\t\t\t}}\n\
            \t\t\t\t\t\"777\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"DecryptionKey\"\t\t\"{}\"\n\t\t\t\t\t}}\n\
            \t\t\t\t\t\"0123\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"DecryptionKey\"\t\t\"{key_400}\"\n\t\t\t\t\t}}\n\
            \t\t\t\t\t\"730\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"name\"\t\t\"no key here\"\n\t\t\t\t\t}}\n\
            \t\t\t\t}}\n\
            \t\t\t}}\n\t\t}}\n\t}}\n}}\n",
            key_400.to_ascii_uppercase(),
            "aa".repeat(32),
        );
        let keys = parse_depot_keys(&vdf);
        assert_eq!(
            keys,
            vec![
                ("400".to_string(), key_400.to_string()),
                ("620".to_string(), key_620.to_string()),
            ]
        );
    }
}
