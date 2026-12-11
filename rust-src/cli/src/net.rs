//! The network seam and its production implementation
//! (specsheet section 4, layer 7; IF-7, FR-13, FR-14).
//!
//! Everything that talks to the network is written against two
//! operations, so the whole updater family runs offline in tests and in
//! the differential harness while production dials the real thing.
//!
//! Port notes (specsheet section 4, phase 8): ureq 3.4.2 with its
//! default features gives rustls + ring + webpki-roots, so certificate
//! verification never reads the host trust store. `Proxy::try_from_env`
//! is python's `getproxies()` order - the environment first
//! (ALL_PROXY/HTTPS_PROXY/HTTP_PROXY, NO_PROXY honoured) and, on
//! windows when the environment is empty, the HKCU Internet Settings
//! fallback through the crate's `win-system-proxy` feature. A 4xx/5xx
//! answer is an error here too (ureq's default status-as-error against
//! urlopen's HTTPError). The timeout values are python's - 60 s forced,
//! 6 s non-forced, 1800 s for a binary download - and they are the
//! parity contract: ureq's `timeout_global` caps the whole request
//! while urlopen's timeout is per socket operation, a mechanism
//! difference recorded in the port notes, not a behaviour change.

use std::io::{Read, Write};
use std::time::Duration;

use crate::pyfs;
use ureq::ResponseExt;

/// python's `User-Agent` for every request.
pub const USER_AGENT: &str = "ytsumrizer";
/// `DL_TIMEOUT`: the binary-download ceiling, 30 minutes.
pub const DL_TIMEOUT: u64 = 1800;
/// `CHECK_TIMEOUT`: the non-forced auto-update check (audit F3, owner
/// pinned 2026-10-14 - a black-holed network must not stall the first
/// keystroke).
pub const CHECK_TIMEOUT: u64 = 6;
/// `http_text`'s own default: the forced text fetches.
pub const FORCED_TIMEOUT: u64 = 60;

/// The read block python's `http_file` streams with (`1 << 16`).
const CHUNK: usize = 1 << 16;

/// The download byte budget (P10): a transfer past 512 MiB aborts
/// mid-stream, removes its `.part` and answers an error naming the
/// budget - far above the largest current asset (the 63 MiB linux
/// tar), and it bounds disk before any digest verdict.
pub const FILE_BUDGET: u64 = 512 << 20;

/// The metadata text ceiling: release bodies and checksum pages are
/// small documents, and `http_text` answers have no digest gate, so a
/// larger response is refused instead of buffered (native-only guard).
const TEXT_CAP: u64 = 8 << 20;

/// What python's `http_file` returns: `(got, final_url, total)`.
#[derive(Debug, PartialEq)]
pub struct FileOutcome {
    pub bytes: i64,
    pub final_url: String,
    pub content_length: i64,
}

/// The network as the rest of the port sees it: `http_text` and
/// `http_file`, python's two helpers, and nothing else. Errors are the
/// printed text python would have interpolated, so a caller can print
/// them the way python prints an exception.
pub trait HttpRt {
    /// `http_text(url, timeout)`: UTF-8 with replacement, like python's
    /// `decode("utf-8", "replace")`.
    fn text(&mut self, url: &str, timeout: u64) -> Result<String, String>;

    /// `http_file(url, dest, stage, timeout)`: stream through the
    /// `.part` sibling and rename when complete. `live` receives the
    /// python progress text while bytes arrive (python sets
    /// `stage.live`); it is None where python passed no stage.
    fn file(
        &mut self,
        url: &str,
        dest: &str,
        timeout: u64,
        live: Option<&mut dyn FnMut(&str)>,
    ) -> Result<FileOutcome, String>;
}

/// The production implementation: one pooled agent, python's request
/// shape.
pub struct UreqHttp {
    agent: ureq::Agent,
}

impl Default for UreqHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl UreqHttp {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .user_agent(USER_AGENT)
            // python's getproxies(): the environment first, the windows
            // registry only when no proxy variable is set
            .proxy(ureq::Proxy::try_from_env())
            // urllib sends no Accept header and asks for identity
            // encoding; ureq would otherwise add its own two. Header
            // names are case-insensitive on the wire, but the set and
            // the values are pinned to python's here.
            .accept("")
            .accept_encoding("identity")
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
        }
    }

    fn get(&self, url: &str, timeout: u64) -> Result<ureq::http::Response<ureq::Body>, String> {
        self.agent
            .get(url)
            .config()
            .timeout_global(Some(Duration::from_secs(timeout)))
            .build()
            .call()
            .map_err(error_text)
    }
}

impl HttpRt for UreqHttp {
    fn text(&mut self, url: &str, timeout: u64) -> Result<String, String> {
        let mut res = self.get(url, timeout)?;
        // a declared length past the cap is refused before reading
        if let Some(len) = res.body().content_length().filter(|n| *n > TEXT_CAP) {
            return Err(over_cap_text(len));
        }
        let bytes = read_capped(res.body_mut().as_reader(), TEXT_CAP)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn file(
        &mut self,
        url: &str,
        dest: &str,
        timeout: u64,
        live: Option<&mut dyn FnMut(&str)>,
    ) -> Result<FileOutcome, String> {
        self.file_within(url, dest, timeout, live, FILE_BUDGET)
    }
}

/// Serial for the unique part names; the create-new open is what makes
/// a collision impossible, this only keeps the names apart.
static PART_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The download's staging file beside `dest`, created create-new under
/// a unique `.part-<pid>-<seq>` name: a pre-planted `<dest>.part`
/// symlink is never opened or followed (P48).
fn create_part(dest: &str) -> Result<(std::fs::File, String), String> {
    use std::sync::atomic::Ordering;
    for _ in 0..64 {
        let seq = PART_SEQ.fetch_add(1, Ordering::Relaxed);
        let part = format!("{dest}.part-{}-{seq}", std::process::id());
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)
        {
            Ok(file) => return Ok((file, part)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("no free part name".to_string())
}

impl UreqHttp {
    /// `file` with the byte budget injected, so tests scale it down
    /// instead of serving half a gibibyte (P10).
    fn file_within(
        &mut self,
        url: &str,
        dest: &str,
        timeout: u64,
        mut live: Option<&mut dyn FnMut(&str)>,
        budget: u64,
    ) -> Result<FileOutcome, String> {
        let mut res = self.get(url, timeout)?;
        let final_url = res.get_uri().to_string();
        // python reads the Content-Length header and keeps 0 unless it
        // is all digits, which is what a chunked answer gives
        let total = res
            .body()
            .content_length()
            .map(|n| i64::try_from(n).unwrap_or(i64::MAX))
            .unwrap_or(0);
        let (mut fh, part) = create_part(dest)?;
        let mut reader = res.body_mut().as_reader();
        let mut buf = vec![0u8; CHUNK];
        let mut got: i64 = 0;
        let mut failed: Option<String> = None;
        loop {
            match reader.read(&mut buf) {
                Err(e) => {
                    failed = Some(e.to_string());
                    break;
                }
                Ok(0) => break,
                Ok(read) => {
                    if got + read as i64 > budget as i64 {
                        failed = Some(format!("download exceeds the {budget}-byte budget"));
                        break;
                    }
                    if let Err(e) = fh.write_all(&buf[..read]) {
                        failed = Some(e.to_string());
                        break;
                    }
                    got += read as i64;
                    if let Some(report) = live.as_deref_mut()
                        && total > 0
                    {
                        report(&format!(
                            "downloading ffmpeg - {:.0} / {:.0} MB",
                            got as f64 / 1048576.0,
                            total as f64 / 1048576.0
                        ));
                    }
                }
            }
        }
        drop(fh);
        if let Some(e) = failed {
            pyfs::remove_quiet(&part);
            return Err(e);
        }
        // every error path removes the staging file (P52)
        if let Err(e) = pyfs::replace(&part, dest) {
            pyfs::remove_quiet(&part);
            return Err(e.to_string());
        }
        Ok(FileOutcome {
            bytes: got,
            final_url,
            content_length: total,
        })
    }
}

/// Read a body to EOF, refusing buffers past `cap`. Over-cap answers
/// are a capped failure, not a truncation: the callers parse or digest
/// what they get, and a truncated document fails later and worse.
fn read_capped(mut reader: impl std::io::Read, cap: u64) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut buf = vec![0u8; CHUNK];
    loop {
        let read = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if read == 0 {
            return Ok(out);
        }
        if out.len() as u64 + read as u64 > cap {
            return Err(over_cap_text(cap));
        }
        out.extend_from_slice(&buf[..read]);
    }
}

fn over_cap_text(cap: u64) -> String {
    format!("response exceeds the {} MiB cap", cap >> 20)
}

/// ureq's failure text. python's urllib words differ (`HTTP Error
/// 404: Not Found`, `<urlopen error [Errno 11001] ...>`), so every line
/// that interpolates this text is shape-gated in the differential
/// harness, per the plan's rule for exception-text lines.
fn error_text(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(code) => format!("http status {code}"),
        ureq::Error::HostNotFound => "host not found".to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::Mutex;

    /// The environment proxy variables and `NO_PROXY`, the inputs
    /// `Proxy::try_from_env` reads. The tests below change them, so they
    /// take turns.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    const PROXY_VARS: [&str; 8] = [
        "ALL_PROXY",
        "all_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "NO_PROXY",
        "no_proxy",
    ];

    /// Set one variable while the env lock is held (edition 2024: the
    /// process environment is unsafe to touch while other threads may
    /// read it, so every write here is inside one locked region).
    fn set_var(key: &str, value: &str) {
        unsafe { std::env::set_var(key, value) };
    }

    /// Run `body` with no inherited proxy and `NO_PROXY` covering
    /// loopback, so a test reaches its own listener whatever this
    /// machine's environment says, then put the environment back.
    fn env_test<T>(body: impl FnOnce() -> T) -> T {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved: Vec<Option<String>> = PROXY_VARS.iter().map(|k| std::env::var(k).ok()).collect();
        for key in PROXY_VARS {
            unsafe { std::env::remove_var(key) };
        }
        set_var("NO_PROXY", "127.0.0.1,localhost");
        let out = body();
        for (key, value) in PROXY_VARS.iter().zip(saved) {
            unsafe {
                match value {
                    Some(v) => std::env::set_var(key, v),
                    None => std::env::remove_var(key),
                }
            }
        }
        out
    }

    /// Read one request head (up to the blank line) off a socket.
    fn read_head(sock: &mut std::net::TcpStream) -> String {
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            match sock.read(&mut byte) {
                Ok(0) | Err(_) => break,
                Ok(_) => head.push(byte[0]),
            }
        }
        String::from_utf8_lossy(&head).into_owned()
    }

    /// One loopback connection: answer with a canned response, hand
    /// back the request head so the test can assert what was dialed.
    fn one_shot(response: Vec<u8>) -> (u16, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let head = read_head(&mut sock);
            sock.write_all(&response).unwrap();
            sock.flush().unwrap();
            head
        });
        (port, handle)
    }

    fn ok_response(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    /// The same answer with a raw body, so a test can put bytes on the
    /// wire that are not valid UTF-8.
    fn ok_response_bytes(body: &[u8]) -> Vec<u8> {
        let mut out = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        out.extend_from_slice(body);
        out
    }

    fn scratch(name: &str) -> String {
        let dir = std::env::temp_dir()
            .join(format!("ytsumrizer-net-test-{}-{name}", std::process::id()))
            .to_string_lossy()
            .into_owned();
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn text_reads_a_loopback_body_with_the_product_user_agent() {
        env_test(|| {
            assert_eq!(USER_AGENT, "ytsumrizer");
            let (port, server) = one_shot(ok_response("hello").into_bytes());
            let mut http = UreqHttp::new();
            let body = http
                .text(&format!("http://127.0.0.1:{port}/v"), FORCED_TIMEOUT)
                .unwrap();
            let head = server.join().unwrap();
            assert_eq!(body, "hello");
            // header names are case-insensitive on the wire; ureq spells
            // them lowercase, urllib capitalises - the value is the pin
            assert!(
                head.to_lowercase()
                    .contains(&format!("user-agent: {USER_AGENT}\r\n")),
                "{head}"
            );
            // python's request shape: no Accept header, identity
            // encoding
            assert!(!head.to_lowercase().contains("\naccept:"), "{head}");
            assert!(
                head.to_lowercase()
                    .contains("\naccept-encoding: identity\r\n"),
                "{head}"
            );
        });
    }

    #[test]
    fn text_replaces_an_undecodable_byte_like_python() {
        env_test(|| {
            // 0x80 is a lone continuation byte and 0xe9 a lone lead byte:
            // both invalid, both replaced, the ascii between them kept
            let (port, server) = one_shot(ok_response_bytes(&[0x80, b'x', 0xe9, b'y']));
            let mut http = UreqHttp::new();
            let body = http
                .text(&format!("http://127.0.0.1:{port}/v"), FORCED_TIMEOUT)
                .unwrap();
            server.join().unwrap();
            // python's errors="replace" semantics
            assert_eq!(body, "\u{fffd}x\u{fffd}y");
        });
    }

    #[test]
    fn a_declared_length_past_the_cap_is_refused_before_reading() {
        env_test(|| {
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                TEXT_CAP + 1
            );
            let (port, server) = one_shot(head.into_bytes());
            let mut http = UreqHttp::new();
            let err = http
                .text(&format!("http://127.0.0.1:{port}/v"), FORCED_TIMEOUT)
                .unwrap_err();
            server.join().unwrap();
            assert_eq!(err, over_cap_text(TEXT_CAP));
        });
    }

    #[test]
    fn read_capped_keeps_small_answers_and_refuses_larger_ones() {
        let data: Vec<u8> = (0..=9u8).collect();
        assert_eq!(read_capped(std::io::Cursor::new(&data), 10).unwrap(), data);
        assert_eq!(read_capped(std::io::Cursor::new(&data), 11).unwrap(), data);
        assert_eq!(
            read_capped(std::io::Cursor::new(&[]), 1).unwrap(),
            Vec::<u8>::new()
        );
        let err = read_capped(std::io::Cursor::new(&data), 9).unwrap_err();
        assert_eq!(err, over_cap_text(9));
    }

    #[test]
    fn a_status_error_is_an_error() {
        env_test(|| {
            let (port, server) = one_shot(
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_string()
                    .into_bytes(),
            );
            let mut http = UreqHttp::new();
            let err = http
                .text(&format!("http://127.0.0.1:{port}/v"), FORCED_TIMEOUT)
                .unwrap_err();
            server.join().unwrap();
            assert_eq!(err, "http status 404");
        });
    }

    /// G8 proxy evidence, offline: with HTTP_PROXY pointing at a
    /// loopback listener, the request must reach that listener naming
    /// the target host - which is what "the proxy was dialed" looks
    /// like on the wire. ureq opens a CONNECT tunnel even for plain
    /// http (urllib sends an absolute-form GET); the dial is the
    /// parity, the framing is ureq's and recorded as such.
    #[test]
    fn the_environment_proxy_is_dialed() {
        env_test(|| {
            let (port, server) = one_shot(ok_response("ok").into_bytes());
            set_var("HTTP_PROXY", &format!("http://127.0.0.1:{port}"));
            {
                let dir = scratch("proxy");
                let dest = format!("{dir}/asset.zip");
                let mut http = UreqHttp::new();
                let result = http.file("http://example.invalid/asset.zip", &dest, DL_TIMEOUT, None);
                let head = server.join().unwrap();
                assert!(
                    head.starts_with("CONNECT example.invalid:80 HTTP/1.1\r\n"),
                    "the proxy listener must receive the dial: {head}"
                );
                // a CONNECT is not a 200-answerable request, so ureq
                // reports the tunnel refusal the fake proxy sent as a
                // protocol error - which is itself the proof that no
                // direct dial happened
                let err = result.unwrap_err();
                assert!(err.contains("invalid HTTP version"), "{err}");
                // nothing was staged: the .part name stays empty-free
                assert!(!std::path::Path::new(&dest).exists());
                assert!(!std::path::Path::new(&format!("{dest}.part")).exists());
                std::fs::remove_dir_all(&dir).unwrap();
            }
        });
    }

    /// And the same dial with a proxy that answers the CONNECT and then
    /// serves the tunnelled request, so the whole transfer through the
    /// proxy is proven, not just the dial.
    #[test]
    fn a_tunnelled_download_lands_on_disk() {
        env_test(|| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = std::thread::spawn(move || {
                let (mut sock, _) = listener.accept().unwrap();
                let connect = read_head(&mut sock);
                sock.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                    .unwrap();
                sock.flush().unwrap();
                let tunnelled = read_head(&mut sock);
                sock.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
                )
                .unwrap();
                sock.flush().unwrap();
                (connect, tunnelled)
            });
            set_var("HTTP_PROXY", &format!("http://127.0.0.1:{port}"));
            {
                let dir = scratch("proxy-tunnel");
                let dest = format!("{dir}/asset.zip");
                let mut http = UreqHttp::new();
                let out = http
                    .file("http://example.invalid/asset.zip", &dest, DL_TIMEOUT, None)
                    .unwrap();
                let (connect, tunnelled) = server.join().unwrap();
                assert!(
                    connect.starts_with("CONNECT example.invalid:80"),
                    "{connect}"
                );
                // inside the tunnel the request is origin-form, as any
                // proxy-transported request would be
                assert!(
                    tunnelled.starts_with("GET /asset.zip HTTP/1.1\r\n"),
                    "{tunnelled}"
                );
                assert_eq!(out.bytes, 5);
                assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
                assert!(!std::path::Path::new(&format!("{dest}.part")).exists());
                std::fs::remove_dir_all(&dir).unwrap();
            }
        });
    }

    #[test]
    fn file_reports_progress_and_the_final_url() {
        env_test(|| {
            // 3.5 MiB: the whole-MB counter rounds it to 4
            let payload = "x".repeat(3_670_016);
            let (port, server) = one_shot(ok_response(&payload).into_bytes());
            let dir = scratch("file");
            let dest = format!("{dir}/blob");
            let mut http = UreqHttp::new();
            let mut seen: Vec<String> = Vec::new();
            let out = {
                let mut report = |text: &str| seen.push(text.to_string());
                http.file(
                    &format!("http://127.0.0.1:{port}/blob"),
                    &dest,
                    DL_TIMEOUT,
                    Some(&mut report),
                )
                .unwrap()
            };
            server.join().unwrap();
            assert_eq!(out.bytes, 3_670_016);
            assert_eq!(out.content_length, 3_670_016);
            assert_eq!(out.final_url, format!("http://127.0.0.1:{port}/blob"));
            // one live text per read of the stream: the read sizes are
            // the transport's business, so the count is not pinned - the
            // text shape and the closing value are
            assert!(
                seen.len() >= 56,
                "at least one text per 64 KiB: {}",
                seen.len()
            );
            assert!(
                seen.iter()
                    .all(|t| t.starts_with("downloading ffmpeg - ") && t.ends_with(" / 4 MB")),
                "{seen:?}"
            );
            assert_eq!(
                seen.last().map(String::as_str),
                Some("downloading ffmpeg - 4 / 4 MB")
            );
            assert_eq!(std::fs::read(&dest).unwrap().len(), 3_670_016);
            std::fs::remove_dir_all(&dir).unwrap();
        });
    }

    /// P10: a body larger than the (test-scaled) budget aborts
    /// mid-download naming the budget, and leaves no `.part` behind.
    #[test]
    fn a_download_past_the_byte_budget_aborts_and_removes_the_part() {
        env_test(|| {
            let payload = "x".repeat(200_000);
            let (port, server) = one_shot(ok_response(&payload).into_bytes());
            let dir = scratch("file-budget");
            let dest = format!("{dir}/blob");
            let mut http = UreqHttp::new();
            let err = http
                .file_within(
                    &format!("http://127.0.0.1:{port}/blob"),
                    &dest,
                    DL_TIMEOUT,
                    None,
                    65_536,
                )
                .unwrap_err();
            // the server may lose the race against the abort; its
            // thread outcome is not the assertion
            let _ = server.join();
            assert_eq!(err, "download exceeds the 65536-byte budget");
            assert!(!std::path::Path::new(&dest).exists());
            assert!(!std::path::Path::new(&format!("{dest}.part")).exists());
            std::fs::remove_dir_all(&dir).unwrap();
        });
    }

    /// P48: a symlink planted at the predictable `<dest>.part` name is
    /// never followed - the download stages under a unique part name,
    /// lands on `dest`, and leaves the sentinel byte-identical.
    #[cfg(unix)]
    #[test]
    fn a_planted_part_symlink_is_never_followed() {
        env_test(|| {
            let (port, server) = one_shot(ok_response("hello").into_bytes());
            let dir = scratch("file-part-link");
            let dest = format!("{dir}/blob");
            let sentinel = format!("{dir}/sentinel");
            std::fs::write(&sentinel, b"keep me").unwrap();
            std::os::unix::fs::symlink(&sentinel, format!("{dest}.part")).unwrap();
            let mut http = UreqHttp::new();
            let out = http
                .file(
                    &format!("http://127.0.0.1:{port}/blob"),
                    &dest,
                    DL_TIMEOUT,
                    None,
                )
                .unwrap();
            server.join().unwrap();
            assert_eq!(out.bytes, 5);
            assert_eq!(std::fs::read(&dest).unwrap(), b"hello");
            assert_eq!(
                std::fs::read(&sentinel).unwrap(),
                b"keep me",
                "the planted link target is untouched"
            );
            let mut names: Vec<String> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            assert_eq!(
                names,
                ["blob", "blob.part", "sentinel"],
                "no staging file is left behind"
            );
            std::fs::remove_dir_all(&dir).unwrap();
        });
    }

    /// P52: a failed final replace removes the staging file too - no
    /// `.part` of either naming survives an error path.
    #[test]
    fn a_failed_replace_leaves_no_part_behind() {
        env_test(|| {
            let (port, server) = one_shot(ok_response("hello").into_bytes());
            let dir = scratch("file-replace-fail");
            let dest = format!("{dir}/blob");
            std::fs::create_dir(&dest).unwrap();
            let mut http = UreqHttp::new();
            let err = http
                .file(
                    &format!("http://127.0.0.1:{port}/blob"),
                    &dest,
                    DL_TIMEOUT,
                    None,
                )
                .unwrap_err();
            server.join().unwrap();
            assert!(!err.is_empty(), "the replace refusal is reported");
            let mut names: Vec<String> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            assert_eq!(names, ["blob"], "no staging file is left behind");
            assert!(std::path::Path::new(&dest).is_dir());
            std::fs::remove_dir_all(&dir).unwrap();
        });
    }

    /// G8 evidence for audit F3's ceiling, measured rather than asserted:
    /// the non-forced check must give up in about six seconds when the
    /// network is black-holed, because it runs on the main thread before
    /// the first keystroke is read. `10.255.255.1` is RFC1918 and
    /// unroutable, so the connect hangs until the ceiling fires.
    ///
    /// Ignored by default: it needs a real six-second hang and a network
    /// that drops (not refuses) the address, which CI has no business
    /// spending. Run it by hand:
    ///
    ///     cargo test -p ytsumrizer --lib -- --ignored timeout_ceiling
    ///
    /// Measured 2026-10-15 on the WSL dev box: 6.01 s, `timeout: global`.
    /// CPython's `urlopen(timeout=6)` against the same address measured
    /// 6.01 s (`URLError`) the same day, so the value - not the mechanism
    /// - is the parity.
    #[test]
    #[ignore = "needs a six-second hang against an unroutable address"]
    fn timeout_ceiling_is_six_seconds_against_a_black_holed_host() {
        env_test(|| {
            let mut http = UreqHttp::new();
            let start = std::time::Instant::now();
            let err = http
                .text("http://10.255.255.1:9/x", CHECK_TIMEOUT)
                .expect_err("an unroutable address must not answer");
            let elapsed = start.elapsed().as_secs_f64();
            println!("elapsed {elapsed:.2} s, error {err}");
            assert!(
                (CHECK_TIMEOUT as f64 - 1.0..=CHECK_TIMEOUT as f64 + 3.0).contains(&elapsed),
                "the 6 s ceiling fired in {elapsed:.2} s"
            );
        });
    }
}
