//! Minimal blocking HTTPS GET client built on Windows' WinHTTP, so the app
//! needs no TLS crate and automatically honours the system proxy.
//!
//! Only used from worker threads; every request opens its own session which
//! is cheap enough for the handful of requests the store UI makes.

/// Performs a GET request with a timeout (seconds) and a response size cap.
/// Returns the response body for 2xx responses.
pub fn get(url: &str, timeout_secs: u32, max_bytes: usize) -> Result<Vec<u8>, String> {
    imp::request("GET", url, "SteamBro/1.0.7 (Steam store browser)", &[], None, timeout_secs, max_bytes)
}

/// Performs a GET request with custom User-Agent and extra `(name, value)` headers.
pub fn get_with_headers(
    url: &str,
    user_agent: &str,
    extra_headers: &[(&str, &str)],
    timeout_secs: u32,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    imp::request("GET", url, user_agent, extra_headers, None, timeout_secs, max_bytes)
}

/// Streams a GET request, invoking `on_progress(bytes_read, total_bytes)` on each
/// chunk. Returning `false` from `on_progress` aborts the download immediately.
pub fn get_with_progress(
    url: &str,
    user_agent: &str,
    extra_headers: &[(&str, &str)],
    timeout_secs: u32,
    max_bytes: usize,
    on_progress: &mut dyn FnMut(usize, Option<usize>) -> bool,
) -> Result<Vec<u8>, String> {
    imp::request_streaming(
        "GET",
        url,
        user_agent,
        extra_headers,
        None,
        timeout_secs,
        max_bytes,
        on_progress,
    )
}

/// Performs a POST request with a body and extra `(name, value)` headers.
pub fn post_with_headers(
    url: &str,
    user_agent: &str,
    extra_headers: &[(&str, &str)],
    body: &[u8],
    timeout_secs: u32,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    imp::request("POST", url, user_agent, extra_headers, Some(body), timeout_secs, max_bytes)
}

/// Performs a POST request, returning the body plus any of `capture_headers` the response
/// actually carried (name -> value, case as the server sent it). Used where a caller needs a
/// response header back (e.g. a remaining-quota count) rather than just the body.
pub fn post_capturing_headers(
    url: &str,
    user_agent: &str,
    extra_headers: &[(&str, &str)],
    body: &[u8],
    timeout_secs: u32,
    max_bytes: usize,
    capture_headers: &[&str],
) -> Result<(Vec<u8>, std::collections::HashMap<String, String>), String> {
    imp::request_capturing("POST", url, user_agent, extra_headers, Some(body), timeout_secs, max_bytes, capture_headers)
}

/// Opens an `http(s)` or `steam://` URL with the user's default handler.
pub fn open_external(url: &str) -> Result<(), String> {
    imp::open_external(url)
}

/// Last-resort GET via the `curl.exe` every Windows 10 1803+/11 ships in `System32` - confirmed
/// directly on this machine that some GitHub release-asset redirects (a 302 to
/// release-assets.githubusercontent.com with mid-handshake TLS renegotiation) make WinHTTP hang
/// past any timeout while curl's own schannel usage completes in a few seconds. Used only as a
/// final fallback after the normal WinHTTP path has already failed, not the default path.
pub fn get_via_curl(url: &str, timeout_secs: u32, max_bytes: usize) -> Result<Vec<u8>, String> {
    let tmp = std::env::temp_dir().join(format!("steambro_curlfetch_{}.bin", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("curl.exe");
        c.creation_flags(0x0800_0000);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-sL", "-f", "--max-time", &timeout_secs.to_string(), "-o"]).arg(&tmp).arg(url);
    let status = cmd.status().map_err(|e| format!("couldn't run curl.exe: {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("curl.exe exited with {status}"));
    }
    let bytes = std::fs::read(&tmp).map_err(|e| format!("curl.exe produced no readable output: {e}"))?;
    let _ = std::fs::remove_file(&tmp);
    if bytes.len() > max_bytes {
        return Err("response too large".to_string());
    }
    Ok(bytes)
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS, WINHTTP_QUERY_CUSTOM,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WinHttpSetOption, WinHttpSetTimeouts,
    };
    use std::collections::HashMap;

    struct Handle(*mut c_void);

    impl Handle {
        fn new(p: *mut c_void, what: &str) -> Result<Self, String> {
            if p.is_null() {
                Err(format!("{what}: {}", std::io::Error::last_os_error()))
            } else {
                Ok(Self(p))
            }
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Splits `https://host[:port]/path?query` into its parts.
    pub(crate) fn parse_url(url: &str) -> Result<(bool, String, u16, String), String> {
        let (scheme, rest) = url
            .split_once("://")
            .ok_or_else(|| format!("invalid url: {url}"))?;
        let secure = match scheme.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => false,
            other => return Err(format!("unsupported scheme {other}")),
        };
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], rest[i..].to_string()),
            None => (rest, "/".to_string()),
        };
        // Drop any userinfo (not used by Steam endpoints).
        let authority = authority.rsplit('@').next().unwrap_or(authority);
        let (host, port) = if let Some(bracket_end) = authority.rfind(']') {
            // IPv6 literal: [::1] or [::1]:443
            let tail = &authority[bracket_end + 1..];
            let port = match tail.strip_prefix(':') {
                Some(p) => p.parse::<u16>().map_err(|_| format!("invalid port in {url}"))?,
                None => {
                    if secure {
                        443
                    } else {
                        80
                    }
                }
            };
            (&authority[..=bracket_end], port)
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h, p.parse::<u16>().map_err(|_| format!("invalid port in {url}"))?),
                None => (authority, if secure { 443 } else { 80 }),
            }
        };
        if host.is_empty() {
            return Err(format!("missing host in {url}"));
        }
        Ok((secure, host.trim_matches(|c| c == '[' || c == ']').to_string(), port, path))
    }

    pub fn request(
        verb_str: &str,
        url: &str,
        user_agent: &str,
        extra_headers: &[(&str, &str)],
        body: Option<&[u8]>,
        timeout_secs: u32,
        max_bytes: usize,
    ) -> Result<Vec<u8>, String> {
        request_capturing(verb_str, url, user_agent, extra_headers, body, timeout_secs, max_bytes, &[]).map(|(b, _)| b)
    }

    pub fn request_capturing(
        verb_str: &str,
        url: &str,
        user_agent: &str,
        extra_headers: &[(&str, &str)],
        body: Option<&[u8]>,
        timeout_secs: u32,
        max_bytes: usize,
        capture_headers: &[&str],
    ) -> Result<(Vec<u8>, HashMap<String, String>), String> {
        let mut noop = |_: usize, _: Option<usize>| true;
        request_capturing_impl(
            verb_str,
            url,
            user_agent,
            extra_headers,
            body,
            timeout_secs,
            max_bytes,
            capture_headers,
            &mut noop,
        )
    }

    pub fn request_streaming(
        verb_str: &str,
        url: &str,
        user_agent: &str,
        extra_headers: &[(&str, &str)],
        body: Option<&[u8]>,
        timeout_secs: u32,
        max_bytes: usize,
        on_progress: &mut dyn FnMut(usize, Option<usize>) -> bool,
    ) -> Result<Vec<u8>, String> {
        request_capturing_impl(
            verb_str,
            url,
            user_agent,
            extra_headers,
            body,
            timeout_secs,
            max_bytes,
            &[],
            on_progress,
        )
        .map(|(b, _)| b)
    }

    #[allow(clippy::too_many_arguments)]
    fn request_capturing_impl(
        verb_str: &str,
        url: &str,
        user_agent: &str,
        extra_headers: &[(&str, &str)],
        body: Option<&[u8]>,
        timeout_secs: u32,
        max_bytes: usize,
        capture_headers: &[&str],
        on_progress: &mut dyn FnMut(usize, Option<usize>) -> bool,
    ) -> Result<(Vec<u8>, HashMap<String, String>), String> {
        match request_with_access_type(WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, verb_str, url, user_agent, extra_headers, body, timeout_secs, max_bytes, capture_headers, on_progress) {
            Ok(v) => Ok(v),
            Err(e) if e.starts_with("HTTP ") || e == "cancelled" => Err(e),
            Err(_) => request_with_access_type(WINHTTP_ACCESS_TYPE_NO_PROXY, verb_str, url, user_agent, extra_headers, body, timeout_secs, max_bytes, capture_headers, on_progress),
        }
    }

    fn query_header(request: *mut c_void, name: &str) -> Option<String> {
        let name_w = wide(name);
        let mut len: u32 = 0;
        unsafe {
            WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_CUSTOM,
                name_w.as_ptr(),
                std::ptr::null_mut(),
                &mut len,
                std::ptr::null_mut(),
            );
            if len == 0 {
                return None;
            }
            let mut buf: Vec<u16> = vec![0u16; (len as usize) / 2];
            let ok = WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_CUSTOM,
                name_w.as_ptr(),
                buf.as_mut_ptr() as *mut c_void,
                &mut len,
                std::ptr::null_mut(),
            );
            if ok == 0 {
                return None;
            }
            let s = String::from_utf16_lossy(&buf);
            let s = s.trim_end_matches('\0').trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn request_with_access_type(
        access_type: u32,
        verb_str: &str,
        url: &str,
        user_agent: &str,
        extra_headers: &[(&str, &str)],
        body: Option<&[u8]>,
        timeout_secs: u32,
        max_bytes: usize,
        capture_headers: &[&str],
        on_progress: &mut dyn FnMut(usize, Option<usize>) -> bool,
    ) -> Result<(Vec<u8>, HashMap<String, String>), String> {
        let (secure, host, port, path) = parse_url(url)?;
        let timeout_ms = timeout_secs.saturating_mul(1000).min(i32::MAX as u32) as i32;
        unsafe {
            let agent = wide(user_agent);
            let session = Handle::new(
                WinHttpOpen(
                    agent.as_ptr(),
                    access_type,
                    std::ptr::null(),
                    std::ptr::null(),
                    0,
                ),
                "WinHttpOpen",
            )?;
            WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, timeout_ms);

            let host_w = wide(&host);
            let connect = Handle::new(WinHttpConnect(session.0, host_w.as_ptr(), port, 0), "WinHttpConnect")?;

            let verb = wide(verb_str);
            let path_w = wide(&path);
            let mut flags = 0u32;
            if secure {
                flags |= WINHTTP_FLAG_SECURE;
            }
            // NOTE: pass null referrer/accept types.
            let request = Handle::new(
                WinHttpOpenRequest(
                    connect.0,
                    verb.as_ptr(),
                    path_w.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    flags,
                ),
                "WinHttpOpenRequest",
            )?;

            // Follow redirects (some Steam endpoints bounce through akamai).
            let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
            WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                &policy as *const u32 as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );

            let mut header_str = String::from("Accept: application/json, image/*, */*\r\n");
            if body.is_some() {
                header_str.push_str("Content-Type: application/json\r\n");
            }
            for (k, v) in extra_headers {
                header_str.push_str(k);
                header_str.push_str(": ");
                header_str.push_str(v);
                header_str.push_str("\r\n");
            }
            let headers = wide(&header_str);
            let (body_ptr, body_len) = match body {
                Some(b) => (b.as_ptr() as *const c_void, b.len() as u32),
                None => (std::ptr::null(), 0),
            };
            if WinHttpSendRequest(
                request.0,
                headers.as_ptr(),
                (headers.len() - 1) as u32,
                body_ptr,
                body_len,
                body_len,
                0,
            ) == 0
            {
                return Err(format!("request failed: {}", std::io::Error::last_os_error()));
            }
            if WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0 {
                return Err(format!("no response: {}", std::io::Error::last_os_error()));
            }

            let mut status: u32 = 0;
            let mut status_len = std::mem::size_of::<u32>() as u32;
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut status as *mut u32 as *mut c_void,
                &mut status_len,
                std::ptr::null_mut(),
            );
            let total_len: Option<usize> = query_header(request.0, "Content-Length")
                .and_then(|s| s.trim().parse::<usize>().ok())
                .filter(|&n| n > 0);
            let mut out: Vec<u8> = Vec::with_capacity(total_len.unwrap_or(0).min(64 * 1024 * 1024));
            let mut chunk = vec![0u8; 64 * 1024];
            loop {
                let mut read: u32 = 0;
                let ok = WinHttpReadData(
                    request.0,
                    chunk.as_mut_ptr() as *mut c_void,
                    chunk.len() as u32,
                    &mut read,
                );
                if ok == 0 {
                    return Err(format!("read failed: {}", std::io::Error::last_os_error()));
                }
                if read == 0 {
                    break;
                }
                out.extend_from_slice(&chunk[..read as usize]);
                if out.len() > max_bytes {
                    return Err("response too large".into());
                }
                if !on_progress(out.len(), total_len) {
                    return Err("cancelled".into());
                }
            }
            // a non-2xx response's body often carries the real, specific error (an api's own json
            // {"error": "..."}) - keep it in the error string instead of collapsing to "HTTP 502"
            // and losing the one piece of information a caller could actually act on.
            if !(200..300).contains(&status) {
                let body_text = String::from_utf8_lossy(&out);
                return Err(if body_text.trim().is_empty() {
                    format!("HTTP {status}")
                } else {
                    format!("HTTP {status}: {}", body_text.trim())
                });
            }
            if out.is_empty() {
                return Err("empty response".into());
            }
            let mut captured = HashMap::new();
            for name in capture_headers {
                if let Some(v) = query_header(request.0, name) {
                    captured.insert((*name).to_string(), v);
                }
            }
            Ok((out, captured))
        }
    }

    /// Hands a URL to the shell (default browser, or the Steam client for
    /// `steam://` links).
    pub fn open_external(url: &str) -> Result<(), String> {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        // Only pass schemes we mean to hand to the shell.
        let lower = url.to_ascii_lowercase();
        if !(lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("steam://")) {
            return Err("refusing to open unsupported URL".into());
        }
        let verb = wide("open");
        let file = wide(url);
        unsafe {
            // ShellExecuteW returns a value > 32 on success.
            let result = ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
            if result as isize > 32 {
                Ok(())
            } else {
                Err(format!("could not open {url}"))
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn request(
        _verb_str: &str,
        _url: &str,
        _user_agent: &str,
        _extra_headers: &[(&str, &str)],
        _body: Option<&[u8]>,
        _timeout_secs: u32,
        _max_bytes: usize,
    ) -> Result<Vec<u8>, String> {
        Err("this build only supports Windows (WinHTTP)".into())
    }

    pub fn request_capturing(
        _verb_str: &str,
        _url: &str,
        _user_agent: &str,
        _extra_headers: &[(&str, &str)],
        _body: Option<&[u8]>,
        _timeout_secs: u32,
        _max_bytes: usize,
        _capture_headers: &[&str],
    ) -> Result<(Vec<u8>, std::collections::HashMap<String, String>), String> {
        Err("this build only supports Windows (WinHTTP)".into())
    }

    pub fn request_streaming(
        _verb_str: &str,
        _url: &str,
        _user_agent: &str,
        _extra_headers: &[(&str, &str)],
        _body: Option<&[u8]>,
        _timeout_secs: u32,
        _max_bytes: usize,
        _on_progress: &mut dyn FnMut(usize, Option<usize>) -> bool,
    ) -> Result<Vec<u8>, String> {
        Err("this build only supports Windows (WinHTTP)".into())
    }

    pub fn open_external(_url: &str) -> Result<(), String> {
        Err("this build only supports Windows".into())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::imp::parse_url;

    #[test]
    fn url_parsing() {
        let parse_url_check = parse_url;
        assert_eq!(
            parse_url_check("https://store.steampowered.com/api/appdetails?appids=1").unwrap(),
            (true, "store.steampowered.com".into(), 443, "/api/appdetails?appids=1".into())
        );
        assert_eq!(
            parse_url_check("http://example.com").unwrap(),
            (false, "example.com".into(), 80, "/".into())
        );
        assert_eq!(
            parse_url_check("https://example.com:8443/x").unwrap(),
            (true, "example.com".into(), 8443, "/x".into())
        );
        assert!(parse_url_check("ftp://example.com").is_err());
    }
}
