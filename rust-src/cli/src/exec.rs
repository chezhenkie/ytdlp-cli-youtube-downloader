//! Process execution (specsheet section 4, layer 5): the frozen failure
//! sentence and the subtitle verdict lines (FR-10, IF-4), the download
//! run itself (FR-7: two pump threads, an escape-only KeyWatch, the kill
//! tree, the 6-line stderr tail), the partial/work-folder cleanup
//! (FR-11) and the subtitle pass (FR-9). The process surface is a seam
//! (`RunRt`), so the differential harness scripts whole runs offline;
//! the real one spawns yt-dlp and never touches the network.

use crate::args;
use crate::config::{self, Obj, Value};
use crate::pyfs;
use crate::pytext::{py_repr_str, py_rstrip, py_split_ws, py_strip};
use crate::resolve::{self, ShapeKind};
use crate::term::{self, A_AMBER, ascii_safe, c};
use crate::tty::{self, Out, ReadOutcome, Reader, SharedSink, Stage};
use std::sync::mpsc;
use std::time::Duration;

mod run;

pub use run::{
    ChildHandle, EscapeWatch, InterruptScope, KillFn, RunRt, SpawnFn, Spawned, WatchFn, exit_code,
    interrupt_pending, output_bounded_real, set_interrupt,
};

mod mdconvert;
mod srtstripper;

/// Frozen sentence for a failed run: the rc always, yt-dlp's error line
/// when there is one, full length - the old `err[:WIDTH]` cut kept the
/// error class but dropped the tail (FR-10).
pub fn fail_sentence(rc: i64, err: &str) -> String {
    if err.is_empty() {
        format!("downloading - failed (rc={rc})")
    } else {
        format!("downloading - failed (rc={rc}): {err}")
    }
}

/// Short reason for a failed subtitle pass, classified from yt-dlp's
/// last error line. None when nothing is recognizable - the caller then
/// shows no second line.
/// Whether `low` (already lowercased) carries 429 as a token: an
/// occurrence bounded by non-digits or the string edges, so an error
/// mentioning 14290 or 4290 never classifies as a rate limit (P31).
fn has_429_token(low: &str) -> bool {
    let bytes = low.as_bytes();
    low.match_indices("429").any(|(i, _)| {
        let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
        let after = i + 3;
        let after_ok = after >= bytes.len() || !bytes[after].is_ascii_digit();
        before_ok && after_ok
    })
}

pub fn sub_fail_reason(err: Option<&str>) -> Option<String> {
    let low = err.unwrap_or("").to_lowercase();
    if has_429_token(&low) || low.contains("too many requests") {
        return Some("the subtitle api answered 429 too many requests".to_string());
    }
    if low.contains("timed out") || low.contains("timeout") {
        return Some("the subtitle request timed out".to_string());
    }
    if low.contains("connection") || low.contains("network") || low.contains("unreachable") {
        return Some("the network was unreachable".to_string());
    }
    None
}

/// Verdict lines for a subtitle pass that exited 0: (verdict, miss_note).
/// miss_note is empty when codes were read, else the IF-4 parse-miss line:
/// yt-dlp succeeded but the stdout scrape read nothing, which points at
/// reworded upstream output rather than missing subs.
pub fn sub_success_lines(codes: &[String]) -> (String, String) {
    if !codes.is_empty() {
        let joined = codes
            .iter()
            .map(|code| ascii_safe(code))
            .collect::<Vec<_>>()
            .join(", ");
        (format!("subtitles - {joined}"), String::new())
    } else {
        (
            "subtitles - none available".to_string(),
            "note: yt-dlp reported success but no subtitle files were read \
             - wording may have changed, please report"
                .to_string(),
        )
    }
}

/// The one-line verdict for a failed subtitle pass that wrote nothing:
/// the video is kept and the screen stays on one line whatever yt-dlp
/// said. The classified reason stays on the partial-pass path where
/// files landed.
pub fn sub_fail_line() -> &'static str {
    "subtitles - could not download (video kept)"
}

/// Verdict lines for a subtitle pass that exited nonzero after writing
/// files: yt-dlp fails the whole pass when one requested track fails, but
/// the tracks it did write are on disk and are kept. Empty when nothing
/// was written, so the caller falls back to the hard failure lines.
pub fn sub_partial_lines(codes: &[String], err: Option<&str>) -> Vec<String> {
    if codes.is_empty() {
        return Vec::new();
    }
    let (verdict, _) = sub_success_lines(codes);
    let mut lines = vec![verdict];
    if let Some(reason) = sub_fail_reason(err) {
        lines.push(format!("subtitle error - {reason}"));
    }
    lines
}

/// The primary subtag of a yt-dlp `%(language)s` answer: `nl-NL` ->
/// `nl`, `zh-Hans` -> `zh`. The missing answer (`NA`) and placeholder
/// words are not languages.
pub(crate) fn primary_subtag(raw: &str) -> Option<String> {
    let head = raw.trim().split(['-', '_']).next().unwrap_or("");
    let code = head.to_ascii_lowercase();
    if !(2..=3).contains(&code.len()) || !code.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    if matches!(code.as_str(), "na" | "none" | "null" | "unknown" | "und") {
        return None;
    }
    Some(code)
}

/// The plain codes in the subtitle setting. Patterns and wildcards are
/// left out because they are not comparable with one language; the
/// fallback only skips a retry when the video language was asked for by
/// name already.
pub(crate) fn requested_codes(langs: &str) -> Vec<String> {
    langs
        .split(',')
        .map(|t| t.trim().to_ascii_lowercase())
        .filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .collect()
}

// ------------------------------------------------- download support

/// `temp_dir(s)`: the work folder for yt-dlp intermediates, inside the
/// output folder (FR-8: per-chunk fragments, `.part` files, `.ytdl`
/// resume markers and pre-merge files all land here).
pub fn temp_dir(saved: &Obj, auto: Option<&str>, root: &str) -> Result<String, ShapeKind> {
    Ok(resolve::py_path_join(
        &resolve::resolve_outdir(saved, auto, root)?,
        resolve::TEMP_DIR_NAME,
    ))
}

/// `drop_temp_dir(s)`: remove the work folder when it ends empty; a
/// failed run keeps its partials there for resume (FR-11). The native
/// run ends no longer use this shape - see `drop_temp_dir_force` - but
/// the function keeps python's semantics for its selftest checks.
pub fn drop_temp_dir(saved: &Obj, auto: Option<&str>, root: &str) {
    if let Ok(dir) = temp_dir(saved, auto, root) {
        let _ = std::fs::remove_dir(dir);
    }
}

/// Native-only (FR-11 amendment, owner-decided 2026-10-16c): the work
/// folder never survives a run - every ending removes it with whatever
/// it holds. Python's `drop_temp_dir` keeps a non-empty folder for
/// resume; the native rule is unconditional (nothing of value survives,
/// so the 429-subtitle keep-for-retry across runs does not apply).
pub fn drop_temp_dir_force(saved: &Obj, auto: Option<&str>, root: &str) {
    if let Ok(dir) = temp_dir(saved, auto, root) {
        pyfs::rmtree_quiet(&dir);
    }
}

/// `newest_since(folder, since, slack)`: newest file with an mtime at or
/// just after `since`, as a path rendered like python's `str(Path(...))`
/// (the value is only ever printed, and pathlib normalizes separators -
/// the raw read_dir spelling can be mixed on windows, caught by the
/// windows differential run). `None` when the folder is unreadable or
/// holds no candidate. Ties keep the first file read (python's glob
/// order; fixtures keep mtimes distinct).
pub fn newest_since(folder: &str, since: f64, slack: f64) -> Option<String> {
    newest_since_skipping(folder, since, slack, &[])
}

/// `newest_since` over fresh files, skipping the named extensions. The
/// saved-file report uses it so the line names the media, not the info
/// field or the summary text the same run wrote beside it.
fn newest_since_skipping(folder: &str, since: f64, slack: f64, skip: &[&str]) -> Option<String> {
    let entries = std::fs::read_dir(folder).ok()?;
    let mut best: Option<(f64, String)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        // one stat per entry: is_file and the mtime answer from the
        // same metadata call (audit perf 8)
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .map(|x| x.to_ascii_lowercase());
        if ext.as_deref().is_some_and(|e| skip.contains(&e)) {
            continue;
        }
        let Some(mtime) = resolve::mtime_from_meta(&meta) else {
            continue;
        };
        let text = path.to_string_lossy().into_owned();
        if mtime >= since - slack && best.as_ref().is_none_or(|(bm, _)| mtime > *bm) {
            best = Some((mtime, text));
        }
    }
    best.map(|(_, path)| resolve::path_render(&path))
}

/// The wall clock a run start is stamped with (seconds since epoch).
fn now_secs() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Escape-stop cleanup: fresh partials out of the work folder, then the
/// folder itself gone (FR-11). Returns the verdict tail, empty when no
/// partial file was removed.
fn stop_cleanup(s: &Obj, auto: Option<&str>, root: &str, since: f64) -> String {
    let removed = match temp_dir(s, auto, root) {
        Ok(dir) => clean_partials(&dir, since, 5.0),
        Err(_) => Vec::new(),
    };
    drop_temp_dir_force(s, auto, root);
    if removed.is_empty() {
        String::new()
    } else {
        format!(
            ", cleaned {} partial file{}",
            removed.len(),
            if removed.len() == 1 { "" } else { "s" }
        )
    }
}

/// FR-21: yt-dlp writes the info field as a fixed `...description` file;
/// the field reads as a text file, so the successful run renames the fresh
/// `*.description` next to the media to `.txt` (best effort, silent).
/// A snapshot taken before the pass keeps an unrelated file in a shared
/// output folder out of the rename.
pub struct DescriptionSnapshot(Vec<(String, f64)>);

pub fn descriptions_snapshot(folder: &str) -> DescriptionSnapshot {
    DescriptionSnapshot(description_files(folder))
}

/// The `.txt` paths a fresh description rename produced, in directory order.
fn rename_fresh_descriptions(folder: &str, before: &DescriptionSnapshot) -> Vec<String> {
    let mut renamed = Vec::new();
    for (path, mtime) in description_files(folder) {
        let fresh = match before.0.iter().find(|(seen, _)| seen == &path) {
            Some((_, old)) => mtime > *old,
            None => true,
        };
        if !fresh {
            continue;
        }
        let txt = std::path::Path::new(&path).with_extension("txt");
        if txt.exists() {
            continue;
        }
        if std::fs::rename(&path, &txt).is_ok() {
            renamed.push(resolve::path_render(&txt.to_string_lossy()));
        }
    }
    renamed
}

/// The `.description` files `folder` holds with their mtimes.
fn description_files(folder: &str) -> Vec<(String, f64)> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let mut found: Vec<(String, f64)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        // another tool's uppercase .DESCRIPTION renames like yt-dlp's (P34)
        let is_description = path
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("description"));
        if !is_description {
            continue;
        }
        let Some(mtime) = resolve::mtime_from_meta(&meta) else {
            continue;
        };
        found.push((resolve::path_render(&path.to_string_lossy()), mtime));
    }
    found
}

/// The bulk rename used by the selftest; production call sites use the
/// snapshot form so an unrelated file in a shared folder is left alone.
pub fn rename_descriptions(folder: &str) -> usize {
    rename_fresh_descriptions(folder, &DescriptionSnapshot(Vec::new())).len()
}

/// One `*.part*` match (python `folder.glob("*.part*")`; fnmatch is
/// case-insensitive on windows).
fn name_is_part(name: &str) -> bool {
    if cfg!(windows) {
        name.to_lowercase().contains(".part")
    } else {
        name.contains(".part")
    }
}

/// One `*.ytdl` match (python `folder.glob("*.ytdl")`).
fn name_is_ytdl(name: &str) -> bool {
    if cfg!(windows) {
        name.to_lowercase().ends_with(".ytdl")
    } else {
        name.ends_with(".ytdl")
    }
}

/// `clean_partials(folder, since, slack)`: delete fresh `*.part*` and
/// `*.ytdl` leftovers after a stopped download; returns the removed
/// names (the caller prints the count; the harness sorts them).
pub fn clean_partials(folder: &str, since: f64, slack: f64) -> Vec<String> {
    let mut removed = Vec::new();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return removed;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name_is_part(&name) || name_is_ytdl(&name)) {
            continue;
        }
        // one stat per entry: is_file and the mtime answer from the
        // same metadata call (audit perf 8)
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Some(mtime) = resolve::mtime_from_meta(&meta) else {
            continue;
        };
        if mtime < since - slack {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            removed.push(name);
        }
    }
    removed
}

/// The language code out of a subtitle file name: python's
/// `name.rsplit(".", 2)[-2] if name.count(".") >= 2 else name`.
fn sub_code(name: &str) -> String {
    if name.matches('.').count() >= 2 {
        let parts: Vec<&str> = name.rsplitn(3, '.').collect();
        parts[1].to_string()
    } else {
        name.to_string()
    }
}

/// The media title out of yt-dlp's `[download] Destination:` line: the
/// last path component without the extension, and without the
/// `.f<format>` suffix a chosen stream of a merge carries, so both
/// streams of one file answer the same name. Wording that is not the
/// destination line answers None and keeps feeding the live progress.
fn destination_title(body: &str) -> Option<String> {
    let path = body.strip_prefix("Destination:")?.trim();
    if path.is_empty() {
        return None;
    }
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let mut stem = match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    };
    if let Some(i) = stem.rfind('.') {
        let suffix = &stem[i + 1..];
        if let Some(digits) = suffix.strip_prefix('f')
            && !digits.is_empty()
            && digits.chars().all(|ch| ch.is_ascii_digit())
        {
            stem = &stem[..i];
        }
    }
    if stem.is_empty() {
        None
    } else {
        Some(ascii_safe(stem))
    }
}

/// Receive one pump completion by `deadline` (P27): the send is the
/// pump thread's last act, so receiving it joins the thread without
/// holding its handle.
fn recv_before<T>(rx: &mpsc::Receiver<T>, deadline: std::time::Instant) -> Option<T> {
    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
    if remaining.is_zero() {
        None
    } else {
        rx.recv_timeout(remaining).ok()
    }
}

/// Await both pump completions under one shared deadline instead of
/// two sequential waits (P27). A pipe held open past the deadline -
/// a grandchild inheriting stdout after the kill - answers empty
/// results and the run still returns within the bound.
fn drain_pumps(
    out_rx: &mpsc::Receiver<(Vec<String>, Option<String>)>,
    err_rx: &mpsc::Receiver<Vec<String>>,
    timeout: Duration,
) -> ((Vec<String>, Option<String>), Vec<String>) {
    let deadline = std::time::Instant::now() + timeout;
    (
        recv_before(out_rx, deadline).unwrap_or_default(),
        recv_before(err_rx, deadline).unwrap_or_default(),
    )
}

/// `run_download(binary, opts, stage)`: run yt-dlp with no input; escape
/// stops it and the caller cleans partials. stdout is piped so
/// `[download]` progress lines feed the stage line, subtitle write lines
/// are collected for the subtitle verdict, stderr keeps a 6-line tail
/// for the failure sentence. Returns (rc, stopped, err, sub_codes); the
/// error line is untruncated and already ascii_safe (FR-10).
pub fn run_download(
    binary: &str,
    opts: &[String],
    stage: Option<&Stage>,
    use_color: bool,
    rt: &mut RunRt,
) -> (i64, bool, String, Vec<String>) {
    let spawned = match (rt.spawn)(binary, opts) {
        Ok(spawned) => spawned,
        // python's Popen raise would traceback; the port speaks instead
        // (recorded deviation, unreachable once the probe succeeded)
        Err(e) => {
            return (
                2,
                false,
                format!("could not start yt-dlp: {}", ascii_safe(&e.to_string())),
                Vec::new(),
            );
        }
    };
    let Spawned {
        stdout,
        stderr,
        mut child,
    } = spawned;
    let live = stage.map(Stage::live_handle);

    let (out_tx, out_rx) = mpsc::channel::<(Vec<String>, Option<String>)>();
    std::thread::spawn(move || {
        let mut codes: Vec<String> = Vec::new();
        let mut reader = stdout;
        let mut buf: Vec<u8> = Vec::with_capacity(512);
        let mut read_err: Option<String> = None;
        loop {
            match run::read_line_capped(&mut *reader, &mut buf, run::MAX_PUMP_LINE) {
                Ok(true) => {}
                Ok(false) => break,
                Err(e) => {
                    // a pump read error is named, never a silent break (P33)
                    read_err = Some(ascii_safe(&format!("read error: {e}")));
                    break;
                }
            }
            let decoded = String::from_utf8_lossy(&buf);
            let line = py_rstrip(&decoded);
            if let Some(rest) = line.strip_prefix("[download]") {
                // remote progress text: controls stripped before it is
                // colored or painted (P05), unicode titles keep their text
                let body = term::control_safe(&py_split_ws(rest).join(" "));
                if body.starts_with("Destination:")
                    && let Some(handle) = &live
                    && let Some(title) = destination_title(&body)
                {
                    // the file yt-dlp resolved, painted above the spinner
                    handle.set_title(&title);
                }
                // no Destination flash: it would replace the spinner
                if !body.is_empty()
                    && !body.starts_with("Destination:")
                    && let Some(handle) = &live
                {
                    let text = if use_color {
                        term::color_progress(&body)
                    } else {
                        body
                    };
                    handle.set(Some(text));
                }
            } else if let Some((_, rest)) = line.split_once("Writing video subtitles to:") {
                codes.push(sub_code(py_strip(rest)));
            }
        }
        let _ = out_tx.send((codes, read_err));
    });

    let (err_tx, err_rx) = mpsc::channel::<Vec<String>>();
    std::thread::spawn(move || {
        let mut tail: Vec<String> = Vec::new();
        let mut reader = stderr;
        let mut buf: Vec<u8> = Vec::with_capacity(512);
        loop {
            match run::read_line_capped(&mut *reader, &mut buf, run::MAX_PUMP_LINE) {
                Ok(true) => {}
                Ok(false) => break,
                Err(e) => {
                    // appended to the run's error text, not swallowed (P33)
                    tail.push(format!("read error: {e}"));
                    if tail.len() > 6 {
                        tail.remove(0);
                    }
                    break;
                }
            }
            let decoded = String::from_utf8_lossy(&buf);
            let line = py_rstrip(&decoded);
            if !line.is_empty() {
                tail.push(line.to_string());
                if tail.len() > 6 {
                    tail.remove(0);
                }
            }
        }
        let _ = err_tx.send(tail);
    });

    enum Finish {
        Rc(i64),
        Stopped,
        Cancelled,
    }
    let mut watch = (rt.watch)();
    let finish = loop {
        if let Some(rc) = child.poll() {
            break Finish::Rc(rc);
        }
        if watch.escape_hit() {
            (rt.kill)(&mut *child);
            break Finish::Stopped;
        }
        if (rt.interrupted)() {
            (rt.kill)(&mut *child);
            break Finish::Cancelled;
        }
        (rt.sleep_frame)();
    };
    drop(watch);
    match finish {
        Finish::Stopped => {
            // join the pumps through their completion sends (P27)
            let _ = drain_pumps(&out_rx, &err_rx, Duration::from_millis(2000));
            (-1, true, String::new(), Vec::new())
        }
        Finish::Cancelled => {
            let _ = drain_pumps(&out_rx, &err_rx, Duration::from_millis(2000));
            (-1, false, "cancelled".to_string(), Vec::new())
        }
        Finish::Rc(rc) => {
            // python joins each pump with a 2.0 s timeout; the two
            // completions share that one bound now (P27)
            let ((sub_codes, read_err), tail) =
                drain_pumps(&out_rx, &err_rx, Duration::from_millis(2000));
            let mut err = String::new();
            for line in tail.iter().rev() {
                if line.contains("ERROR") || line.to_lowercase().contains("error") {
                    err = py_strip(line).to_string();
                    break;
                }
            }
            if err.is_empty()
                && let Some(last) = tail.last()
            {
                err = py_strip(last).to_string();
            }
            if err.is_empty()
                && let Some(re) = read_err
            {
                err = re;
            }
            (rc, false, ascii_safe(&err), sub_codes)
        }
    }
}

/// What the offered-track probe read: the video's own language plus the
/// native (uploaded) and automatic caption tracks youtube lists for it.
/// The `l` conversion joins a dict's keys, so the whole offer costs well
/// under a kilobyte per video.
#[derive(Debug, Default, Clone)]
pub(crate) struct OfferedTracks {
    pub lang: Option<String>,
    pub native: Vec<String>,
    pub auto: Vec<String>,
}

/// Why an offered-track probe or retry stopped early.
#[derive(Debug)]
enum StopKind {
    Escape,
    Interrupt,
}

/// One quiet three-field extraction, used only after a subtitle pass
/// wrote nothing. The escape watch stays live, so a stop during the probe
/// keeps the FR-11 shape instead of hanging the run; the kind tells the
/// caller whether the stop was escape (rc 130) or Ctrl+C (rc -1).
#[derive(Debug)]
enum OfferProbe {
    Offer(OfferedTracks),
    Missing,
    /// The probe itself failed (spawn or nonzero exit), named so the
    /// walk can say so instead of reading as "no tracks offered" (P33).
    Failed(String),
    Stopped(StopKind),
}

/// A track key yt-dlp can request: a 2-3 letter primary subtag plus
/// optional regional subtags (`de-DE`, `zh-Hans`, `de-orig`). Anything
/// else in the joined list (the `NA` placeholder, `live_chat`) is not a
/// subtitle track.
fn is_track_key(key: &str) -> bool {
    let mut parts = key.split('-');
    let Some(first) = parts.next() else {
        return false;
    };
    if !(2..=3).contains(&first.chars().count())
        || !first.chars().all(|ch| ch.is_ascii_alphabetic())
        || primary_subtag(first).is_none()
    {
        return false;
    }
    parts.all(|p| {
        (2..=8).contains(&p.chars().count()) && p.chars().all(|ch| ch.is_ascii_alphanumeric())
    })
}

/// The track keys in one `%(...)l` line, or none for the `NA` placeholder.
fn track_keys(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|key| is_track_key(key))
        .map(str::to_string)
        .collect()
}

/// Whether the configured pattern would have selected this track key: a
/// plain code matches the key itself and its regional variants (`en`,
/// `en-US`), never a longer suffix (`en-nP7-2PuUl7o`, a native track
/// youtube exposes under a generated suffix). Regional codes in the
/// setting match the key exactly.
fn requested_pattern_hit(key: &str, requested: &[String]) -> bool {
    let (primary, rest) = match key.split_once('-') {
        Some((head, tail)) => (head, Some(tail)),
        None => (key, None),
    };
    requested.iter().any(|code| {
        if code.contains('-') {
            return key.eq_ignore_ascii_case(code);
        }
        primary.eq_ignore_ascii_case(code)
            && match rest {
                None => true,
                Some(region) => {
                    region.len() == 2 && region.chars().all(|ch| ch.is_ascii_uppercase())
                }
            }
    })
}

/// Whether the track's primary subtag is one the user asked for, whatever
/// suffix youtube gave the key.
fn requested_primary_hit(key: &str, requested: &[String]) -> bool {
    primary_subtag(key).is_some_and(|p| {
        requested
            .iter()
            .any(|code| code.split('-').next() == Some(p.as_str()))
    })
}

/// The retry order after a pass wrote nothing. Uploaded native tracks and
/// the video's own language are the tracks youtube serves; generated
/// translations are left out because they answer 429 by design (v2.8.6).
/// The keys the configured pass already selected come last, so a
/// transient failure still ends with a repeat of the request. One pass per
/// entry.
pub(crate) fn fallback_candidates(offer: &OfferedTracks, requested: &[String]) -> Vec<String> {
    let lang = offer.lang.as_deref();
    let mut ranked: Vec<(u8, String)> = Vec::new();
    let push = |rank: u8, key: &str, ranked: &mut Vec<(u8, String)>| {
        if !ranked.iter().any(|(_, held)| held == key) {
            ranked.push((rank, key.to_string()));
        }
    };
    for key in &offer.native {
        let tried = requested_pattern_hit(key, requested);
        let rank = if tried {
            5
        } else if primary_subtag(key).as_deref() == lang {
            0
        } else if requested_primary_hit(key, requested) {
            2
        } else {
            3
        };
        push(rank, key, &mut ranked);
    }
    if let Some(code) = lang
        && !requested_pattern_hit(code, requested)
    {
        push(1, code, &mut ranked);
    }
    for key in &offer.auto {
        let tried = requested_pattern_hit(key, requested);
        let rank = if primary_subtag(key).as_deref() == lang {
            if tried { 6 } else { 4 }
        } else if lang.is_none() {
            if tried { 6 } else { 7 }
        } else {
            continue;
        };
        push(rank, key, &mut ranked);
    }
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, key)| key).collect()
}

/// How many offered tracks one failed pass may try before the run reports
/// the failure; each try is one extractor call plus one caption fetch.
pub(crate) const SUB_FALLBACK_TRIES: usize = 4;

fn probe_offered_tracks(binary: &str, url: &str, rt: &mut RunRt) -> OfferProbe {
    let opts = vec![
        "--skip-download".to_string(),
        "--print".to_string(),
        "%(language)s".to_string(),
        "--print".to_string(),
        "%(subtitles)l".to_string(),
        "--print".to_string(),
        "%(automatic_captions)l".to_string(),
        url.to_string(),
    ];
    let spawned = match (rt.spawn)(binary, &opts) {
        Ok(spawned) => spawned,
        Err(e) => {
            return OfferProbe::Failed(format!(
                "could not start yt-dlp: {}",
                ascii_safe(&e.to_string())
            ));
        }
    };
    let Spawned {
        stdout,
        stderr,
        mut child,
    } = spawned;
    let (tx, rx) = mpsc::channel::<Vec<String>>();
    std::thread::spawn(move || {
        let mut lines: Vec<String> = Vec::new();
        let mut reader = stdout;
        let mut buf: Vec<u8> = Vec::with_capacity(256);
        let mut kept = 0usize;
        while let Ok(true) = run::read_line_capped(&mut *reader, &mut buf, run::MAX_PUMP_LINE) {
            if kept < run::MAX_PROBE_OUTPUT {
                let keep = (run::MAX_PROBE_OUTPUT - kept).min(buf.len());
                kept += keep;
                lines.push(py_rstrip(&String::from_utf8_lossy(&buf[..keep])).to_string());
            }
        }
        let _ = tx.send(lines);
    });
    let (err_tx, err_rx) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let mut reader = stderr;
        let mut sink: Vec<u8> = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match std::io::Read::read(&mut *reader, &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if sink.len() < run::MAX_PUMP_LINE {
                        let keep = (run::MAX_PUMP_LINE - sink.len()).min(n);
                        sink.extend_from_slice(&buf[..keep]);
                    }
                }
            }
        }
        let _ = err_tx.send(());
    });
    let mut watch = (rt.watch)();
    let mut stop_kind: Option<StopKind> = None;
    let mut exit_rc: Option<i64> = None;
    loop {
        if let Some(rc) = child.poll() {
            exit_rc = Some(rc);
            break;
        }
        if watch.escape_hit() {
            (rt.kill)(&mut *child);
            stop_kind = Some(StopKind::Escape);
            break;
        }
        if (rt.interrupted)() {
            (rt.kill)(&mut *child);
            stop_kind = Some(StopKind::Interrupt);
            break;
        }
        (rt.sleep_frame)();
    }
    drop(watch);
    // Both reader threads are joined through their completion sends
    // under one shared bound, on the stop return and on exit (P27).
    let deadline = std::time::Instant::now() + Duration::from_millis(2000);
    if let Some(kind) = stop_kind {
        let _ = recv_before(&rx, deadline);
        let _ = recv_before(&err_rx, deadline);
        return OfferProbe::Stopped(kind);
    }
    let lines = recv_before(&rx, deadline).unwrap_or_default();
    let _ = recv_before(&err_rx, deadline);
    if let Some(rc) = exit_rc.filter(|rc| *rc != 0) {
        return OfferProbe::Failed(format!("yt-dlp exited rc={rc}"));
    }
    let Some(first) = lines.first() else {
        return OfferProbe::Missing;
    };
    OfferProbe::Offer(OfferedTracks {
        lang: primary_subtag(first),
        native: track_keys(lines.get(1).map(String::as_str).unwrap_or("")),
        auto: track_keys(lines.get(2).map(String::as_str).unwrap_or("")),
    })
}

// ------------------------------------------------ subtitle fallback

/// The outcome of the offered-track retry walk.
enum FallbackEnd {
    Stopped(StopKind),
    Abort(ShapeKind),
    Done {
        rc: i64,
        err: String,
        codes: Vec<String>,
        files: usize,
    },
}

/// Whether an error line classifies as rate-limited (429), through
/// the same classifier the subtitle verdict prints (P28).
fn rate_limited(err: &str) -> bool {
    sub_fail_reason(Some(err)).is_some_and(|reason| reason.contains("429"))
}

/// The pause between fallback tries after a 429 (P28): 1 s in 10 ms
/// slices (the run's poll tick), polling escape and Ctrl+C every
/// slice so a stop stays instant. None when the pause completes.
fn pause_rate_limited(rt: &mut RunRt) -> Option<StopKind> {
    let mut watch = (rt.watch)();
    for _ in 0..100 {
        if watch.escape_hit() {
            return Some(StopKind::Escape);
        }
        if (rt.interrupted)() {
            return Some(StopKind::Interrupt);
        }
        (rt.sleep_frame)();
    }
    None
}

/// FR-9 fallback walk (v2.9.2): a pass that wrote nothing is retried track
/// by track from the video's own offer until a subtitle file lands. Runs
/// automatically, prints one notice line per track, never asks anything.
/// Escape during any try ends the run like the configured pass did.
#[allow(clippy::too_many_arguments)]
fn retry_offered_tracks(
    s: &Obj,
    url: &str,
    binary: &str,
    ffdir: Option<&str>,
    description: bool,
    ctx: &mut DownloadCtx<'_>,
    st: &mut Stage,
    label: &str,
    langs_text: &str,
    outdir: &str,
    before: &srtstripper::SubSnapshot,
    rc_in: i64,
    err_in: String,
    codes_in: Vec<String>,
    rt: &mut RunRt,
) -> FallbackEnd {
    let (mut rc, mut err, mut codes, mut files) = (rc_in, err_in, codes_in, 0usize);
    // Ctrl+C stops the walk before the probe spawn, exactly as escape
    // does once the probe is running (P29)
    if (rt.interrupted)() {
        return FallbackEnd::Stopped(StopKind::Interrupt);
    }
    let offer = match probe_offered_tracks(binary, url, rt) {
        OfferProbe::Stopped(kind) => return FallbackEnd::Stopped(kind),
        OfferProbe::Failed(msg) => {
            // one line naming the probe failure; the pass verdict stands
            st.done(Some(&format!(
                "{label}subtitle fallback - probe failed: {msg}"
            )));
            return FallbackEnd::Done {
                rc,
                err,
                codes,
                files,
            };
        }
        OfferProbe::Missing => {
            return FallbackEnd::Done {
                rc,
                err,
                codes,
                files,
            };
        }
        OfferProbe::Offer(offer) => offer,
    };
    let requested = requested_codes(langs_text);
    for (index, code) in fallback_candidates(&offer, &requested)
        .into_iter()
        .take(SUB_FALLBACK_TRIES)
        .enumerate()
    {
        // a 429 from the previous try waits 1 s before the next spawn
        // (P28); a stop inside the pause ends the walk with no spawn
        if index > 0
            && rate_limited(&err)
            && let Some(kind) = pause_rate_limited(rt)
        {
            return FallbackEnd::Stopped(kind);
        }
        let line = match offer.lang.as_deref() {
            Some(lang) if primary_subtag(&code).as_deref() == Some(lang) => {
                format!("{label}subtitle fallback - video language {code}")
            }
            _ => format!("{label}subtitle fallback - offered track {code}"),
        };
        st.done(Some(&line));
        let mut s2 = s.clone();
        config::set(&mut s2, "subtitle_langs", Value::Str(code));
        let which = &mut *ctx.which;
        let mut has_node = || which("node").is_some();
        let opts = match args::build_sub_args(
            &s2,
            url,
            ffdir,
            ctx.root,
            ctx.auto,
            description,
            &mut has_node,
        ) {
            Ok(opts) => opts,
            Err(shape) => return FallbackEnd::Abort(shape),
        };
        let (rc2, stopped, err2, codes2) = run_download(binary, &opts, Some(st), ctx.use_color, rt);
        if stopped {
            return FallbackEnd::Stopped(StopKind::Escape);
        }
        if (rt.interrupted)() {
            return FallbackEnd::Stopped(StopKind::Interrupt);
        }
        rc = rc2;
        err = err2;
        codes = codes2;
        files = srtstripper::subs_written(outdir, before).len();
        if files > 0 {
            break;
        }
    }
    FallbackEnd::Done {
        rc,
        err,
        codes,
        files,
    }
}

// --------------------------------------------------- download context

/// Everything `do_download` reads from its world (python reads module
/// globals, the filesystem and the console).
pub struct DownloadCtx<'a> {
    pub root: &'a str,
    pub is_windows: bool,
    pub use_color: bool,
    pub stdin_tty: bool,
    pub sink: SharedSink,
    pub out: &'a mut dyn Out,
    pub reader: &'a mut dyn Reader,
    pub auto: Option<&'a str>,
    /// `probe_version` with its memo, shared by the preflight check and
    /// the updater half so both answer from one cache - python's is a
    /// single module-level memo for the whole process
    pub probe: &'a mut dyn FnMut(&str) -> (String, i64),
    /// `which(cmd)`, injected so a test never sees the host's PATH
    pub which: &'a mut dyn FnMut(&str) -> Option<String>,
}

/// python `print(...)`: the text plus its newline, flushed (one write
/// lock per line via the shared sink).
fn print_out(sink: &SharedSink, text: &str) {
    tty::emit_line(sink, text);
}

/// A settings-shape refusal is a run end like every other: the work
/// folder is removed before the refusal is printed (P30), so no
/// temp intermediates survive any ending.
fn shape_abort(shape: ShapeKind, s: &Obj, auto: Option<&str>, root: &str) -> i32 {
    drop_temp_dir_force(s, auto, root);
    tty::write_stderr(&format!(
        "ytsumrizer: settings value refused with python shape {}\n",
        shape.token()
    ));
    1
}

/// The shared download prelude (FR-7): the yt-dlp gate, the grouped
/// preflight stage and the ffmpeg lookup. `kind` only picks the wording
/// of the missing-ffmpeg line. Returns the binary and the ffmpeg dir, or
/// the rc the caller answers with.
fn preflight(s: &Obj, ctx: &mut DownloadCtx, kind: &str) -> Result<(String, Option<String>), i32> {
    let bin_dir = resolve::py_path_join(ctx.root, "bin");
    let platform = resolve::host_platform();
    let binary = match resolve::find_yt_dlp(s, &bin_dir, &platform, ctx.which) {
        Ok(Some(binary)) => binary,
        Ok(None) => {
            print_out(
                &ctx.sink,
                &format!(
                    "{} yt-dlp not found - put it in bin/ or on PATH, or set yt_dlp_path in config/settings.json",
                    c(ctx.use_color, A_AMBER, "...")
                ),
            );
            return Err(2);
        }
        Err(shape) => return Err(shape_abort(shape, s, ctx.auto, ctx.root)),
    };

    // sub-second preflight checks share one grouped stage line
    let mut st = tty::dot_stage(
        "checking yt-dlp and ffmpeg",
        ctx.use_color,
        ctx.sink.clone(),
    );
    st.start();
    let (ver, vrc) = (ctx.probe)(&binary);
    let ffdir = match resolve::find_ffmpeg_dir(s, &bin_dir, ctx.is_windows, ctx.which) {
        Ok(dir) => dir,
        Err(shape) => {
            st.done(None);
            return Err(shape_abort(shape, s, ctx.auto, ctx.root));
        }
    };
    if vrc != 0 || ver.is_empty() {
        st.done(Some(&format!("yt-dlp check failed (rc={vrc})")));
        return Err(2);
    }
    let ffs = if ffdir.is_some() {
        "yt-dlp, ytsumrizer, ffmpeg are all present".to_string()
    } else if kind == "audio only" {
        "yt-dlp, ytsumrizer are present, ffmpeg is missing - saving original audio".to_string()
    } else {
        "yt-dlp, ytsumrizer are present, ffmpeg is missing - single best file".to_string()
    };
    st.done(Some(&ffs));
    Ok((binary, ffdir))
}

/// The saved file line after a zero-exit media run: the newest fresh file
/// in the output folder, or the folder itself when nothing is fresh.
fn report_saved(ctx: &DownloadCtx, outdir: &str, started: f64) {
    match newest_since_skipping(
        outdir,
        started,
        2.0,
        &["description", "txt", "srt", "vtt", "ass", "ssa"],
    ) {
        None => print_out(&ctx.sink, &format!("saved to {outdir}")),
        Some(path) => {
            let name = std::path::Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.clone());
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            print_out(
                &ctx.sink,
                &format!(
                    "{} done - {} ({:.0}MB)",
                    c(ctx.use_color, A_AMBER, "..."),
                    ascii_safe(&name),
                    size as f64 / 1048576.0
                ),
            );
        }
    }
}

/// `do_download(s, url)`: the whole download flow (FR-7, FR-9, FR-10).
/// Returns the rc the callers use; 130 stops a batch (FR-12).
pub fn do_download(s: &Obj, url: &str, ctx: &mut DownloadCtx, rt: &mut RunRt) -> i32 {
    let low = url.to_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) {
        print_out(&ctx.sink, &format!("not a URL: {}", py_repr_str(url)));
        return 2;
    }

    let kind = match config::get(s, "run_mode") {
        Some(Value::Str(t)) => t.clone(),
        _ => "video".to_string(),
    };
    let (binary, ffdir) = match preflight(s, ctx, &kind) {
        Ok(pair) => pair,
        Err(rc) => return rc,
    };

    // node goes through the injected which seam like every other
    // binary lookup (audit perf 6): one memoized PATH scan per session,
    // and the lazy call keeps the invariant that node is queried only
    // after output_args succeeded
    let which = &mut *ctx.which;
    let mut has_node = || which("node").is_some();
    let opts = match args::build_args(s, url, ffdir.as_deref(), ctx.root, ctx.auto, &mut has_node) {
        Ok(opts) => opts,
        Err(shape) => return shape_abort(shape, s, ctx.auto, ctx.root),
    };
    let outdir = match resolve::resolve_outdir(s, ctx.auto, ctx.root) {
        Ok(dir) => dir,
        Err(shape) => return shape_abort(shape, s, ctx.auto, ctx.root),
    };

    // FR-9: the subtitle pass runs before the media pass, so the subtitle
    // files are on disk before the video starts. Every outcome stays a
    // report line; the media pass runs whatever the subtitle pass
    // answered, so a rate-limited subtitle api never costs the video.
    if config::get(s, "subtitles").is_some_and(config::py_truthy) {
        let langs_text = match config::get(s, "subtitle_langs") {
            Some(v) => config::py_str(v),
            None => "None".to_string(),
        };
        let mut st2 = tty::dot_stage(
            &format!("subtitles ({langs_text})"),
            ctx.use_color,
            ctx.sink.clone(),
        );
        st2.start();
        let which = &mut *ctx.which;
        let mut has_node = || which("node").is_some();
        let sub_opts = match args::build_sub_args(
            s,
            url,
            ffdir.as_deref(),
            ctx.root,
            ctx.auto,
            false,
            &mut has_node,
        ) {
            Ok(opts) => opts,
            Err(shape) => {
                st2.done(None);
                return shape_abort(shape, s, ctx.auto, ctx.root);
            }
        };
        let sub_started = now_secs();
        let sub_before = srtstripper::subs_snapshot(&outdir);
        let (mut rc2, stopped2, mut err2, mut codes) =
            run_download(&binary, &sub_opts, Some(&st2), ctx.use_color, rt);
        if stopped2 {
            let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
            st2.done(Some(&format!("subtitles - stopped by escape{tail}")));
            return 130;
        }
        if rc2 == -1 {
            let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
            st2.done(Some(&format!("subtitles - cancelled{tail}")));
            return -1;
        }
        let mut files = srtstripper::subs_written(&outdir, &sub_before).len();
        // FR-9 fallback: a pass that wrote no file leaves the requested
        // language unserved, which is what YouTube does for generated
        // translations (429). Walk the offered tracks in order and stop at
        // the first pass that lands a file; the notice names each try.
        if files == 0 {
            match retry_offered_tracks(
                s,
                url,
                &binary,
                ffdir.as_deref(),
                false,
                ctx,
                &mut st2,
                "",
                &langs_text,
                &outdir,
                &sub_before,
                rc2,
                err2,
                codes,
                rt,
            ) {
                FallbackEnd::Stopped(kind) => {
                    let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
                    match kind {
                        StopKind::Escape => {
                            st2.done(Some(&format!("subtitles - stopped by escape{tail}")));
                            return 130;
                        }
                        StopKind::Interrupt => {
                            st2.done(Some(&format!("subtitles - cancelled{tail}")));
                            return -1;
                        }
                    }
                }
                FallbackEnd::Abort(shape) => {
                    st2.done(None);
                    return shape_abort(shape, s, ctx.auto, ctx.root);
                }
                FallbackEnd::Done {
                    rc,
                    err,
                    codes: landed,
                    files: fresh,
                } => {
                    rc2 = rc;
                    err2 = err;
                    codes = landed;
                    files = fresh;
                }
            }
        }
        if rc2 == -1 {
            let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
            st2.done(Some(&format!("subtitles - cancelled{tail}")));
            return -1;
        }
        if files > 0 {
            // files on disk are the proof when the stdout scrape read
            // no codes: derive the verdict codes from the fresh file
            // names instead of answering "none available" (P31)
            let effective: Vec<String> = if codes.is_empty() {
                srtstripper::subs_written(&outdir, &sub_before)
                    .iter()
                    .map(|p| sub_code(p))
                    .collect()
            } else {
                codes.clone()
            };
            let kept = sub_partial_lines(&effective, Some(&err2));
            if kept.is_empty() {
                let (verdict, miss) = sub_success_lines(&effective);
                st2.done(Some(&verdict));
                if !miss.is_empty() {
                    st2.done(Some(&miss));
                }
            } else {
                for line in &kept {
                    st2.done(Some(line.as_str()));
                }
            }
            strip_subtitles(s, ctx, &outdir, &sub_before, rt);
        } else if rc2 == 0 {
            let (verdict, miss) = sub_success_lines(&codes);
            st2.done(Some(&verdict));
            if !miss.is_empty() {
                st2.done(Some(&miss));
            }
        } else {
            st2.done(Some(sub_fail_line()));
        }
    }

    let desc_before = descriptions_snapshot(&outdir);
    let started = now_secs();
    let spinner = term::pick_spinner();
    let mut st = tty::spinner_stage(
        "downloading (escape to stop)",
        spinner,
        ctx.use_color,
        ctx.sink.clone(),
    );
    st.start();
    let (rc, stopped, err, _codes) = run_download(&binary, &opts, Some(&st), ctx.use_color, rt);
    if stopped {
        let tail = stop_cleanup(s, ctx.auto, ctx.root, started);
        st.done(Some(&format!("downloading - stopped by escape{tail}")));
        return 130;
    }
    if rc != 0 {
        let sentence = fail_sentence(rc, &err);
        st.done(Some(&sentence));
        drop_temp_dir_force(s, ctx.auto, ctx.root);
        return rc as i32;
    }

    st.done(Some("downloading - finished"));
    report_saved(ctx, &outdir, started);

    // FR-21: the description file lands as `.description`; the menu
    // field reads as text, so the successful run renames it to `.txt`
    if config::get(s, "info_field").is_some_and(config::py_truthy) {
        rename_fresh_descriptions(&outdir, &desc_before);
    }
    drop_temp_dir_force(s, ctx.auto, ctx.root);
    0
}

/// The srt timecode stripper pass (FR-20): when the setting is on, the
/// standalone srtstripper binary runs over the subtitle files the
/// subtitle pass wrote and the stripped copies land next to them. A
/// missing binary or a failing run is a report line; the download stays
/// successful. Called only after a subtitle pass exited 0, so subs off
/// or a failed pass never reach it.
fn strip_subtitles(
    s: &Obj,
    ctx: &mut DownloadCtx,
    outdir: &str,
    before: &srtstripper::SubSnapshot,
    rt: &mut RunRt,
) {
    if !config::get(s, "srt_stripper").is_some_and(config::py_truthy) {
        return;
    }
    let mode = config::srt_mode(config::get(s, "srt_stripper_mode")).to_string();
    let mut st = tty::dot_stage("srt timecode stripper", ctx.use_color, ctx.sink.clone());
    st.start();
    let bin_dir = resolve::py_path_join(ctx.root, "bin");
    let binary = resolve::find_srtstripper(&bin_dir, ctx.is_windows, &mut *ctx.which);
    let Some(binary) = binary else {
        st.done(Some("srt timecode stripper - not found (bin/ or PATH)"));
        return;
    };
    let paths = srtstripper::subs_written(outdir, before);
    if paths.is_empty() {
        st.done(None);
        return;
    }
    let _ = strip_files(&binary, &paths, &mode, &mut st, rt);
}

/// One strip pass over the given subtitle files: one spawn per file
/// through `RunRt.spawn`, the tool's PASS path reported on the stage.
/// Returns the PASS output paths of the runs that answered Ok with an
/// existing regular file at that path (P04: a PASS naming a missing
/// file is a failed strip, never a counted text), in file order.
fn strip_files(
    binary: &str,
    paths: &[String],
    mode: &str,
    st: &mut Stage,
    rt: &mut RunRt,
) -> Vec<String> {
    let mut written: Vec<String> = Vec::new();
    for path in paths {
        match srtstripper::run_one(binary, path, mode, &mut rt.spawn) {
            Ok(out_path) => {
                // the PASS path is child output: controls stripped for
                // the paint (P05), the real path kept for the count
                let shown = term::control_safe(&out_path);
                if std::fs::metadata(&out_path)
                    .map(|m| m.is_file())
                    .unwrap_or(false)
                {
                    st.done(Some(&format!("srt timecode stripper - {shown}")));
                    written.push(out_path);
                } else {
                    st.done(Some(&format!(
                        "srtstripper failed: PASS path is not a file: {shown}"
                    )));
                }
            }
            Err(text) => st.done(Some(&text)),
        }
    }
    written
}

/// The summary prompt's accepted answers: y, yes, on and 1 start the
/// audio-only pass; n, no, off, 0, an empty line and anything else skip.
pub(crate) fn summary_wants_audio(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "y" | "yes" | "on" | "1"
    )
}

/// The first plain code in the configured subtitle languages, used in the
/// no-subs alpha file name; a wildcard-only list falls back to `en`.
fn summary_lang_code(s: &Obj) -> String {
    let raw = config::get(s, "subtitle_langs")
        .map(config::py_str)
        .unwrap_or_default();
    for token in raw.split(',') {
        let code = token.trim();
        if !code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return code.to_ascii_lowercase();
        }
    }
    "en".to_string()
}

/// FR-22: with no subtitle file there is nothing to strip, but the agent
/// cue is still a text file: the alpha name the stripper would have
/// written, with one line saying no subtitles were available. The stem
/// comes from the fresh description sidecar; without one it is `summary`.
/// Answers the path and whether the write landed (P32), so no caller
/// claims a placeholder that is not on disk.
fn write_no_subs_alpha(folder: &str, descriptions: &[String], s: &Obj) -> (String, bool) {
    let stem = descriptions
        .first()
        .and_then(|path| std::path::Path::new(path).file_stem())
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "summary".to_string());
    let name = format!("{stem}.{} - alpha.txt", summary_lang_code(s));
    let path = resolve::py_path_join(folder, &name);
    let landed = std::fs::write(&path, "no subtitles available\n").is_ok();
    (path, landed)
}

/// Copy one summary run's files into the copy folder under their
/// existing basenames: the folder is created, an existing destination
/// is overwritten, and a destination that is the source file itself
/// (the copy folder is the downloads folder) prints its line without a
/// physical copy. One "copied - <path>" line per file. Returns false
/// when the folder could not be created or a copy failed; the failure
/// line names the copy folder.
fn copy_summary_files(files: &[String], copy_to: &str, ctx: &mut DownloadCtx) -> bool {
    if std::fs::create_dir_all(copy_to).is_err() {
        print_out(&ctx.sink, &format!("summary - could not copy to {copy_to}"));
        return false;
    }
    let mut ok = true;
    for source in files {
        let Some(name) = std::path::Path::new(source)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
        else {
            ok = false;
            continue;
        };
        let dest = resolve::py_path_join(copy_to, &name);
        let same_file = match (std::fs::canonicalize(source), std::fs::canonicalize(&dest)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        if !same_file && std::fs::copy(source, &dest).is_err() {
            ok = false;
            continue;
        }
        print_out(
            &ctx.sink,
            &format!("copied - {}", resolve::path_render(&dest)),
        );
    }
    if !ok {
        print_out(&ctx.sink, &format!("summary - could not copy to {copy_to}"));
    }
    ok
}

/// How one summary run is driven: the menu key asks about the audio
/// pass and copies nothing; the `-s` CLI mode never asks and copies
/// the run's alpha and description files into `copy_to`.
pub struct SummaryOpts {
    pub interactive: bool,
    pub copy_to: Option<String>,
}

/// The summary core (FR-22): the grab behind the `s` key and the `-s`
/// CLI mode. The subtitle pass runs first and the fresh files go
/// through the srt stripper in its text mode, whatever the strip
/// settings say. The interactive variant offers the audio-only pass
/// when that path leaves no text; the non-interactive variant never
/// asks, copies the alpha and description files it wrote into the
/// copy folder, and ends rc 1 when no text landed. On a yes the audio
/// pass runs as a single video in the configured audio format, built
/// from a copy of the settings so the stored playlist stays untouched.
/// Returns the same rc shape as do_download; 130 stops the run.
pub fn do_summary_core(
    s: &Obj,
    url: &str,
    ctx: &mut DownloadCtx,
    rt: &mut RunRt,
    opts: &SummaryOpts,
) -> i32 {
    let low = url.to_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) {
        print_out(&ctx.sink, &format!("not a URL: {}", py_repr_str(url)));
        return 2;
    }
    let (binary, ffdir) = match preflight(s, ctx, "audio only") {
        Ok(pair) => pair,
        Err(rc) => return rc,
    };
    let outdir = match resolve::resolve_outdir(s, ctx.auto, ctx.root) {
        Ok(dir) => dir,
        Err(shape) => return shape_abort(shape, s, ctx.auto, ctx.root),
    };

    let langs_text = match config::get(s, "subtitle_langs") {
        Some(v) => config::py_str(v),
        None => "None".to_string(),
    };
    let mut st = tty::dot_stage(
        &format!("summary - subtitles ({langs_text})"),
        ctx.use_color,
        ctx.sink.clone(),
    );
    st.start();
    let which = &mut *ctx.which;
    let mut has_node = || which("node").is_some();
    let sub_opts = match args::build_sub_args(
        s,
        url,
        ffdir.as_deref(),
        ctx.root,
        ctx.auto,
        true,
        &mut has_node,
    ) {
        Ok(opts) => opts,
        Err(shape) => {
            st.done(None);
            return shape_abort(shape, s, ctx.auto, ctx.root);
        }
    };
    let sub_started = now_secs();
    let sub_before = srtstripper::subs_snapshot(&outdir);
    let desc_before = descriptions_snapshot(&outdir);
    let (mut rc, stopped, err, codes) =
        run_download(&binary, &sub_opts, Some(&st), ctx.use_color, rt);
    if stopped {
        let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
        st.done(Some(&format!("summary - stopped by escape{tail}")));
        return 130;
    }
    if rc == -1 {
        let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
        st.done(Some(&format!("summary - cancelled{tail}")));
        return -1;
    }
    let mut paths = srtstripper::subs_written(&outdir, &sub_before);
    // Same FR-9 walk as a download: no subtitle file after the configured
    // pass means the track is not served; offered tracks are tried in
    // order before the run gives up on text.
    if paths.is_empty() {
        match retry_offered_tracks(
            s,
            url,
            &binary,
            ffdir.as_deref(),
            true,
            ctx,
            &mut st,
            "summary - ",
            &langs_text,
            &outdir,
            &sub_before,
            rc,
            err,
            codes,
            rt,
        ) {
            FallbackEnd::Stopped(kind) => {
                let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
                match kind {
                    StopKind::Escape => {
                        st.done(Some(&format!("summary - stopped by escape{tail}")));
                        return 130;
                    }
                    StopKind::Interrupt => {
                        st.done(Some(&format!("summary - cancelled{tail}")));
                        return -1;
                    }
                }
            }
            FallbackEnd::Abort(shape) => {
                st.done(None);
                return shape_abort(shape, s, ctx.auto, ctx.root);
            }
            FallbackEnd::Done { rc: r, .. } => {
                rc = r;
                paths = srtstripper::subs_written(&outdir, &sub_before);
            }
        }
    }
    if rc == -1 {
        // a cancelled pass never reaches the audio prompt (P29)
        let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
        st.done(Some(&format!("summary - cancelled{tail}")));
        return -1;
    }
    // FR-22: the info field rides every summary pass - the description
    // carries the context and links the text is meant to explain - and
    // lands as `.txt` beside the text whatever the stored setting says.
    let descriptions = rename_fresh_descriptions(&outdir, &desc_before);
    let mut info_saved = !descriptions.is_empty();
    let mut text_saved = false;
    let mut alpha_files: Vec<String> = Vec::new();
    if rc == 0 {
        if paths.is_empty() {
            st.done(Some("summary - no subtitles available"));
        } else {
            st.done(Some(&format!("summary - {} subtitle file(s)", paths.len())));
            let bin_dir = resolve::py_path_join(ctx.root, "bin");
            let stripper = resolve::find_srtstripper(&bin_dir, ctx.is_windows, &mut *ctx.which);
            match stripper {
                Some(stripper) => {
                    let mut st2 =
                        tty::dot_stage("summary - text stripper", ctx.use_color, ctx.sink.clone());
                    st2.start();
                    alpha_files = strip_files(&stripper, &paths, "text", &mut st2, rt);
                    if !alpha_files.is_empty() {
                        st2.done(Some("summary - text saved"));
                        text_saved = true;
                    }
                }
                None => {
                    if opts.interactive {
                        st.done(Some("summary - text stripper not found (bin/ or PATH)"));
                    }
                }
            }
        }
    } else {
        st.done(Some(sub_fail_line()));
    }

    if text_saved {
        print_out(
            &ctx.sink,
            &format!("{} summary - text ready", c(ctx.use_color, A_AMBER, "...")),
        );
        if info_saved {
            print_out(
                &ctx.sink,
                &format!(
                    "{} summary - info field saved",
                    c(ctx.use_color, A_AMBER, "...")
                ),
            );
        }
        if let Some(copy_to) = &opts.copy_to {
            let mut files = alpha_files.clone();
            files.extend(descriptions.iter().cloned());
            if !copy_summary_files(&files, copy_to, ctx) {
                drop_temp_dir_force(s, ctx.auto, ctx.root);
                return 1;
            }
        }
        drop_temp_dir_force(s, ctx.auto, ctx.root);
        return 0;
    }

    // the agent's cue: a text file even when there was nothing to strip
    let mut placeholder: Option<String> = None;
    if paths.is_empty() {
        let (path, landed) = write_no_subs_alpha(&outdir, &descriptions, s);
        placeholder = Some(path.clone());
        if let Some(copy_to) = &opts.copy_to {
            // copy first: the copied claim prints only on copy success
            // (P32); a failed copy already printed its could-not-copy line
            let mut files = Vec::new();
            if landed {
                files.push(path);
            }
            files.extend(descriptions.iter().cloned());
            let copied = copy_summary_files(&files, copy_to, ctx);
            if landed && copied {
                print_out(
                    &ctx.sink,
                    "summary - no text available (copied placeholder)",
                );
            } else if copied {
                print_out(&ctx.sink, &format!("summary - could not copy to {copy_to}"));
            }
            drop_temp_dir_force(s, ctx.auto, ctx.root);
            return 1;
        }
    } else if let Some(copy_to) = &opts.copy_to {
        print_out(&ctx.sink, "summary - text stripper produced no text");
        let _ = copy_summary_files(&descriptions, copy_to, ctx);
        drop_temp_dir_force(s, ctx.auto, ctx.root);
        return 1;
    }

    // No text means no summary. The audio-only run is offered, never
    // started on its own: the user can decline and take the `a` key later.
    let answer = ctx.reader.read_line(
        "  no download possible - audio only for transcribing? y/n: ",
        None,
        ctx.out,
    );
    let wants_audio = match answer {
        ReadOutcome::Line(text) => summary_wants_audio(&text),
        ReadOutcome::Escape => {
            let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
            print_out(&ctx.sink, &format!("  summary - stopped by escape{tail}"));
            return 130;
        }
        ReadOutcome::Interrupted => {
            let tail = stop_cleanup(s, ctx.auto, ctx.root, sub_started);
            print_out(&ctx.sink, &format!("  summary - cancelled{tail}"));
            return -1;
        }
        ReadOutcome::Eof => false,
    };
    if !wants_audio {
        print_out(
            &ctx.sink,
            &c(
                ctx.use_color,
                A_AMBER,
                "  summary - no text, audio download skipped",
            ),
        );
        drop_temp_dir_force(s, ctx.auto, ctx.root);
        return 1;
    }
    // an accepted audio pass takes the placeholder cue away (P32), so
    // no stale "no subtitles available" sits beside the download
    if let Some(path) = &placeholder {
        let _ = std::fs::remove_file(path);
    }
    let mut audio = s.clone();
    config::set(&mut audio, "run_mode", Value::Str("audio only".to_string()));
    config::set(&mut audio, "playlist", Value::Bool(false));
    config::set(&mut audio, "info_field", Value::Bool(true));
    let which = &mut *ctx.which;
    let mut has_node = || which("node").is_some();
    let opts = match args::build_args(
        &audio,
        url,
        ffdir.as_deref(),
        ctx.root,
        ctx.auto,
        &mut has_node,
    ) {
        Ok(opts) => opts,
        Err(shape) => return shape_abort(shape, s, ctx.auto, ctx.root),
    };
    let desc_before_audio = descriptions_snapshot(&outdir);
    let started = now_secs();
    let spinner = term::pick_spinner();
    let mut st = tty::spinner_stage(
        "summary - sound only (escape to stop)",
        spinner,
        ctx.use_color,
        ctx.sink.clone(),
    );
    st.start();
    let (rc, stopped, err, _codes) = run_download(&binary, &opts, Some(&st), ctx.use_color, rt);
    if stopped {
        let tail = stop_cleanup(s, ctx.auto, ctx.root, started);
        st.done(Some(&format!("summary - stopped by escape{tail}")));
        return 130;
    }
    if rc != 0 {
        let sentence = fail_sentence(rc, &err);
        st.done(Some(&sentence));
        drop_temp_dir_force(s, ctx.auto, ctx.root);
        return rc as i32;
    }
    st.done(Some("summary - sound saved"));
    report_saved(ctx, &outdir, started);
    info_saved |= !rename_fresh_descriptions(&outdir, &desc_before_audio).is_empty();
    if info_saved {
        print_out(
            &ctx.sink,
            &format!(
                "{} summary - info field saved",
                c(ctx.use_color, A_AMBER, "...")
            ),
        );
    }
    drop_temp_dir_force(s, ctx.auto, ctx.root);
    0
}

/// The menu `s` key: the interactive core with no copy folder. The
/// stored settings are never written.
pub fn do_summary(s: &Obj, url: &str, ctx: &mut DownloadCtx, rt: &mut RunRt) -> i32 {
    do_summary_core(
        s,
        url,
        ctx,
        rt,
        &SummaryOpts {
            interactive: true,
            copy_to: None,
        },
    )
}

/// The `-s` CLI list: every url in order through the non-interactive
/// core copying into `copy_to`. "url i of n" prints when there is more
/// than one; 130 and -1 stop the list at once and become its code;
/// every other nonzero rc is recorded, the list continues, and the
/// first recorded nonzero is the final code (0 when none was).
pub fn do_summary_list(
    s: &Obj,
    urls: &[String],
    copy_to: &str,
    ctx: &mut DownloadCtx,
    rt: &mut RunRt,
) -> i32 {
    let opts = SummaryOpts {
        interactive: false,
        copy_to: Some(copy_to.to_string()),
    };
    let mut first_nonzero = 0;
    for (index, url) in urls.iter().enumerate() {
        if urls.len() > 1 {
            print_out(&ctx.sink, &format!("url {} of {}", index + 1, urls.len()));
        }
        let rc = do_summary_core(s, url, ctx, rt, &opts);
        if rc == 130 || rc == -1 {
            return rc;
        }
        if first_nonzero == 0 && rc != 0 {
            first_nonzero = rc;
        }
    }
    first_nonzero
}

/// The `--mdconvert`/`-md` list (A2): every input in order through
/// the bundled converter. A missing converter is one whole-run line.
/// Per input: a missing file or a non-markdown extension is refused
/// with no spawn; a stale html beside the input is deleted before the
/// spawn, and only an html present after the run counts as converted
/// (the converter's exit code proves nothing). A failure never stops
/// the list. Returns 0 only when every input converted.
pub fn do_mdconvert_list(inputs: &[String], ctx: &mut DownloadCtx, rt: &mut RunRt) -> i32 {
    let Some(converter) = resolve::find_converter(ctx.root) else {
        print_out(
            &ctx.sink,
            "mdconvert - converter not found (resources/ beside ytsumrizer)",
        );
        return 1;
    };
    let mut ok = true;
    for input in inputs {
        if !mdconvert::is_markdown_file(input) {
            print_out(
                &ctx.sink,
                &format!("mdconvert - not a markdown file: {input}"),
            );
            ok = false;
            continue;
        }
        let html = mdconvert::html_path(input);
        // Only a regular stale html is deleted before the spawn: a
        // directory or symlink at that path is the user's, and the
        // post-run check below answers for it.
        if std::fs::symlink_metadata(&html)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false)
        {
            let _ = std::fs::remove_file(&html);
        }
        let mut start_failed = false;
        if let Err(e) = mdconvert::run_one(&converter, input, &mut rt.spawn) {
            if let Some(detail) = e.strip_prefix("mdconvert failed: could not start: ") {
                start_failed = true;
                print_out(
                    &ctx.sink,
                    &format!("mdconvert - could not start converter: {detail}"),
                );
            } else {
                print_out(&ctx.sink, &e);
            }
        }
        if !start_failed
            && std::fs::metadata(&html)
                .map(|m| m.is_file())
                .unwrap_or(false)
        {
            print_out(
                &ctx.sink,
                &format!("converted - {}", resolve::path_render(&html)),
            );
        } else {
            print_out(
                &ctx.sink,
                &format!("mdconvert - no html produced for {input}"),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 1 }
}

/// The `<lang>` segment a title may end with: two or three ASCII
/// letters, with an optional `-XX` region of two uppercase letters
/// (`en`, `en-GB`).
fn convertok_lang_segment(seg: &str) -> bool {
    match seg.split_once('-') {
        None => (2..=3).contains(&seg.len()) && seg.chars().all(|c| c.is_ascii_alphabetic()),
        Some((primary, region)) => {
            (2..=3).contains(&primary.len())
                && primary.chars().all(|c| c.is_ascii_alphabetic())
                && region.len() == 2
                && region.chars().all(|c| c.is_ascii_uppercase())
        }
    }
}

/// The title part of a passed path's file name (A3): drop the final
/// extension (`.txt`, `.md` or `.html`), then a trailing " - alpha",
/// then a trailing ".<lang>" segment. None when the name carries no
/// such extension. A real title ending in ".en" loses that ending
/// too; the ambiguity is accepted for every input shape alike.
fn convertok_title(path: &str) -> Option<String> {
    let name = std::path::Path::new(path)
        .file_name()?
        .to_string_lossy()
        .into_owned();
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty()
        || !(ext.eq_ignore_ascii_case("txt")
            || ext.eq_ignore_ascii_case("md")
            || ext.eq_ignore_ascii_case("html"))
    {
        return None;
    }
    let stem = stem.strip_suffix(" - alpha").unwrap_or(stem);
    if stem.is_empty() {
        return None;
    }
    if let Some(dot) = stem.rfind('.')
        && dot > 0
        && convertok_lang_segment(&stem[dot + 1..])
    {
        return Some(stem[..dot].to_string());
    }
    Some(stem.to_string())
}

/// Whether a downloads-folder file name belongs to `title`'s delete
/// set: `<title>.txt`, `<title>.description`,
/// `<title>.<lang> - alpha.txt`, or `<title>.<lang>.<ext>` with a
/// subtitle extension. The "." after the title is the collision
/// guard, so a same-prefix other video never matches.
fn convertok_name_matches(name: &str, title: &str) -> bool {
    let Some(rest) = name.strip_prefix(title) else {
        return false;
    };
    // extensions match case-insensitively (P34): another tool's
    // .DESCRIPTION or .EN.SRT is the same delete set as lowercase
    if rest.eq_ignore_ascii_case(".txt") || rest.eq_ignore_ascii_case(".description") {
        return true;
    }
    let Some(inner) = rest.strip_prefix('.') else {
        return false;
    };
    let alpha_suffix = " - alpha.txt";
    let lang = inner.strip_suffix(alpha_suffix).or_else(|| {
        inner.len().checked_sub(alpha_suffix.len()).and_then(|cut| {
            if inner
                .get(cut..)
                .is_some_and(|tail| tail.eq_ignore_ascii_case(alpha_suffix))
            {
                inner.get(..cut)
            } else {
                None
            }
        })
    });
    if let Some(lang) = lang {
        return !lang.is_empty() && !lang.contains('.');
    }
    match inner.rsplit_once('.') {
        Some((lang, ext)) => {
            !lang.is_empty()
                && !lang.contains('.')
                && ["srt", "vtt", "ass", "ssa"]
                    .iter()
                    .any(|e| ext.eq_ignore_ascii_case(e))
        }
        None => false,
    }
}

/// The `--convertok` list (A3): the passed paths are read as names
/// only and need not exist. Inside the resolved downloads folder the
/// tool deletes exactly the regular files of each title's delete set
/// (never directories, never symlinks, never media files); a file
/// matched by two arguments is deleted and reported once. Nothing
/// outside the downloads folder is ever deleted, and the folder is
/// never swept whole. Returns 0 only when every argument deleted at
/// least one file with no failures.
pub fn do_convertok_list(inputs: &[String], s: &Obj, ctx: &mut DownloadCtx) -> i32 {
    let outdir = match resolve::resolve_outdir(s, ctx.auto, ctx.root) {
        Ok(dir) => dir,
        Err(shape) => return shape_abort(shape, s, ctx.auto, ctx.root),
    };
    let mut done: Vec<String> = Vec::new();
    let mut ok = true;
    for input in inputs {
        let Some(title) = convertok_title(input) else {
            let name = std::path::Path::new(input)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| input.clone());
            print_out(
                &ctx.sink,
                &format!("convertok - nothing to delete for {name}"),
            );
            ok = false;
            continue;
        };
        // files an earlier argument already deleted still count for
        // this one, so a duplicate title is reported once, not failed
        let mut matched = done.iter().any(|name| convertok_name_matches(name, &title));
        let mut candidates: Vec<(String, String)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&outdir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !convertok_name_matches(&name, &title) {
                    continue;
                }
                let regular = std::fs::symlink_metadata(entry.path())
                    .map(|m| m.file_type().is_file())
                    .unwrap_or(false);
                if regular {
                    candidates.push((name, entry.path().to_string_lossy().into_owned()));
                }
            }
        }
        candidates.sort();
        for (name, path) in candidates {
            if done.contains(&name) {
                matched = true;
                continue;
            }
            match std::fs::remove_file(&path) {
                Ok(()) => {
                    matched = true;
                    done.push(name);
                    print_out(
                        &ctx.sink,
                        &format!("deleted - {}", resolve::path_render(&path)),
                    );
                }
                Err(e) => {
                    ok = false;
                    print_out(
                        &ctx.sink,
                        &format!(
                            "convertok - could not delete {}: {e}",
                            resolve::path_render(&path)
                        ),
                    );
                }
            }
        }
        if !matched {
            print_out(
                &ctx.sink,
                &format!("convertok - nothing to delete for {title}"),
            );
            ok = false;
        }
    }
    if ok { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testfake::LinesOut;
    use crate::tty::{RecordingOut, ScriptItem, ScriptedReader};
    use crate::ui::WIDTH;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    /// One download test's world: a scratch root with bin/, a scripted
    /// console, a scripted probe and scripted which answers.
    struct InstallWorld {
        dir: String,
        bin_dir: String,
        platform: String,
        lines: Arc<Mutex<Vec<String>>>,
        rec: RecordingOut,
        reader: ScriptedReader,
        probe_answers: VecDeque<(String, i64)>,
        which_answers: Vec<(&'static str, Option<String>)>,
    }

    /// Run a body against a `DownloadCtx` built from an
    /// `InstallWorld`: every seam is a local fake, and the ctx, the
    /// closures and the world's borrows all die with the block. The
    /// continuation form is what keeps them in one lifetime.
    macro_rules! with_ctx {
        ($world:expr, $sink:expr, |$ctx:ident| $body:block) => {{
            let world = $world;
            let InstallWorld {
                rec,
                reader,
                probe_answers,
                which_answers,
                ..
            } = world;
            let is_windows = world.platform == "windows";
            let mut probe = |_binary: &str| {
                probe_answers
                    .pop_front()
                    .unwrap_or_else(|| ("2026.08.19".to_string(), 0))
            };
            let mut which = |cmd: &str| {
                which_answers
                    .iter()
                    .find(|(name, _)| *name == cmd)
                    .and_then(|(_, answer)| answer.clone())
            };
            let mut $ctx = DownloadCtx {
                root: &world.dir,
                is_windows,
                use_color: false,
                stdin_tty: true,
                sink: $sink,
                out: rec,
                reader,
                auto: None,
                probe: &mut probe,
                which: &mut which,
            };
            $body
        }};
    }

    impl InstallWorld {
        /// `platform` only decides the windows spelling of a path here,
        /// so the fixture does not depend on the host.
        fn new(tag: &str, platform: &str) -> Self {
            let dir = scratch(tag);
            let bin_dir = resolve::py_path_join(&dir.to_string_lossy(), "bin");
            std::fs::create_dir_all(&bin_dir).unwrap();
            Self {
                dir: dir.to_string_lossy().into_owned(),
                bin_dir,
                platform: platform.to_string(),
                lines: Arc::new(Mutex::new(Vec::new())),
                rec: RecordingOut::default(),
                reader: ScriptedReader::new(vec![]),
                probe_answers: VecDeque::new(),
                which_answers: Vec::new(),
            }
        }

        /// The sink the tests read back: one line per `emit_line`.
        fn sink(&self) -> SharedSink {
            tty::SharedOut::new(LinesOut {
                lines: Arc::clone(&self.lines),
            })
            .sink()
        }
    }

    #[test]
    fn fail_sentence_matches_selftest_pins() {
        assert_eq!(fail_sentence(7, ""), "downloading - failed (rc=7)");
        let long_err = "ERROR: unable to rename file: [WinError 32] The process cannot \
                        access the file because it is being used by another process";
        assert_eq!(
            fail_sentence(1, long_err),
            "downloading - failed (rc=1): ERROR: unable to rename file: [WinError 32] \
             The process cannot access the file because it is being used by another process"
        );
        assert!(fail_sentence(1, long_err).len() as i64 > WIDTH);
    }

    #[test]
    fn subtitle_fallback_uses_the_primary_subtag() {
        assert_eq!(primary_subtag("nl-NL").as_deref(), Some("nl"));
        assert_eq!(primary_subtag("zh-Hans").as_deref(), Some("zh"));
        assert_eq!(primary_subtag("DE").as_deref(), Some("de"));
        assert_eq!(primary_subtag("NA"), None);
        assert_eq!(primary_subtag(""), None);
        assert_eq!(primary_subtag("english"), None);
        assert_eq!(requested_codes("en,nl"), vec!["en", "nl"]);
        assert!(requested_codes("en.*").is_empty());
    }

    /// FR-9 walk order: the video's native tracks and its own language come
    /// first, generated translations are never tried (429 by design), and
    /// the code that already failed ends the list so a transient failure
    /// still gets its repeat. `live_chat` and the `NA` placeholder are not
    /// tracks.
    #[test]
    fn fallback_candidates_prefer_served_tracks_and_skip_translations() {
        assert_eq!(track_keys("NA"), Vec::<String>::new());
        assert_eq!(track_keys("de, live_chat, en-US"), vec!["de", "en-US"]);
        let offer = OfferedTracks {
            lang: Some("de".to_string()),
            native: vec!["de".to_string(), "es".to_string()],
            auto: vec!["de".to_string(), "en".to_string(), "fr".to_string()],
        };
        assert_eq!(
            fallback_candidates(&offer, &["en".to_string()]),
            vec!["de", "es"]
        );
        // the requested code that just failed is only reached last
        assert_eq!(
            fallback_candidates(&offer, &["de".to_string()]),
            vec!["es", "de"]
        );
        // without a language answer the offered auto tracks are all that is
        // left, retries behind fresh codes
        let blind = OfferedTracks {
            lang: None,
            native: Vec::new(),
            auto: vec!["de".to_string(), "en".to_string()],
        };
        assert_eq!(
            fallback_candidates(&blind, &["en".to_string()]),
            vec!["en", "de"]
        );
        // a native key with a generated suffix was never selected by the
        // plain pattern, so it is fresh and serves the requested language
        // before an unrelated track
        assert!(!requested_pattern_hit(
            "en-nP7-2PuUl7o",
            &["en".to_string()]
        ));
        assert!(requested_pattern_hit("en-US", &["en".to_string()]));
        let suffixed = OfferedTracks {
            lang: None,
            native: vec!["en-nP7-2PuUl7o".to_string(), "ja".to_string()],
            auto: vec!["en".to_string(), "en-US".to_string()],
        };
        assert_eq!(
            fallback_candidates(&suffixed, &["en".to_string()]),
            vec!["en-nP7-2PuUl7o", "ja", "en", "en-US"]
        );
    }

    #[test]
    fn sub_reasons_match_selftest_pins() {
        let r429_src =
            "ERROR: Unable to download video subtitles for 'en': HTTP Error 429: Too Many Requests";
        assert_eq!(
            sub_fail_reason(Some(r429_src)).as_deref(),
            Some("the subtitle api answered 429 too many requests")
        );
        assert_eq!(sub_fail_reason(Some("SOMETHING ODD")), None);
        assert_eq!(sub_fail_reason(None), None);
        assert_eq!(
            sub_fail_reason(Some("HTTP Error 429")).as_deref(),
            Some("the subtitle api answered 429 too many requests")
        );
        assert_eq!(
            sub_fail_reason(Some("The request timed out")).as_deref(),
            Some("the subtitle request timed out")
        );
        assert_eq!(
            sub_fail_reason(Some("connection reset by peer")).as_deref(),
            Some("the network was unreachable")
        );
        // P31: 429 inside a longer number is not a rate-limit token
        assert_eq!(
            sub_fail_reason(Some("ERROR: failed after 14290 tries")),
            None
        );
        assert_eq!(sub_fail_reason(Some("ERROR: packet 4290 lost")), None);
        assert_eq!(
            sub_fail_reason(Some("ERROR: HTTP Error 429: Too Many Requests")).as_deref(),
            Some("the subtitle api answered 429 too many requests")
        );
    }

    #[test]
    fn sub_success_lines_match_selftest_pins() {
        let (verdict, miss) = sub_success_lines(&["en".to_string(), "en-GB".to_string()]);
        assert_eq!(verdict, "subtitles - en, en-GB");
        assert_eq!(miss, "");
        let (verdict, miss) = sub_success_lines(&[]);
        assert_eq!(verdict, "subtitles - none available");
        assert_eq!(
            miss,
            "note: yt-dlp reported success but no subtitle files were read \
             - wording may have changed, please report"
        );
    }

    #[test]
    fn sub_fail_line_matches_selftest_pins() {
        let line = sub_fail_line();
        assert_eq!(line, "subtitles - could not download (video kept)");
        assert!(
            line.chars().count() <= WIDTH as usize,
            "fits the box: {line}"
        );
    }

    // ---- phase 7: download support ----

    /// A throwaway scratch dir per test.
    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ytsumrizer-exec-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn now_secs() -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64()
    }

    #[test]
    fn newest_since_picks_the_newest_fresh_file() {
        let dir = scratch("newest");
        let dir_text = dir.to_string_lossy().into_owned();
        std::fs::write(dir.join("old.txt"), b"x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("new.txt"), b"yy").unwrap();
        std::fs::create_dir(dir.join("sub")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::create_dir(dir.join("sub.part")).unwrap();

        let since = now_secs() - 60.0;
        let newest = newest_since(&dir_text, since, 2.0).expect("a candidate");
        assert!(newest.ends_with("new.txt"), "got {newest}");
        // the mtime gate: everything is older than a future `since`
        assert!(newest_since(&dir_text, now_secs() + 60.0, 2.0).is_none());
        // directories are not candidates (python's is_file)
        assert!(newest_since(&dir.join("sub").to_string_lossy(), since, 2.0).is_none());
        // an unreadable folder answers None like python's OSError branch
        assert!(newest_since(&format!("{dir_text}/gone"), since, 2.0).is_none());
        // the saved-file report skips the info field: a newer .description
        // is not the media the line names
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("movie.mp4"), b"m").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("movie.description"), b"d").unwrap();
        assert!(
            newest_since(&dir_text, since, 2.0)
                .unwrap()
                .ends_with("movie.description")
        );
        assert!(
            newest_since_skipping(&dir_text, since, 2.0, &["description", "txt"])
                .unwrap()
                .ends_with("movie.mp4")
        );
        // a fresh subtitle is a sidecar too, never the media the line names
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("movie.en.srt"), b"s").unwrap();
        assert!(
            newest_since_skipping(
                &dir_text,
                since,
                2.0,
                &["description", "txt", "srt", "vtt", "ass", "ssa"]
            )
            .unwrap()
            .ends_with("movie.mp4")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_descriptions_touches_only_fresh_files() {
        let dir = scratch("desc");
        let dir_text = dir.to_string_lossy().into_owned();
        std::fs::write(dir.join("notes.description"), b"old").unwrap();
        let before = descriptions_snapshot(&dir_text);
        std::fs::write(dir.join("video [id].description"), b"new").unwrap();
        let renamed = rename_fresh_descriptions(&dir_text, &before);
        assert_eq!(renamed.len(), 1);
        assert!(dir.join("video [id].txt").exists());
        assert!(!dir.join("video [id].description").exists());
        assert!(dir.join("notes.description").exists());
        assert!(!dir.join("notes.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_descriptions_never_overwrites_an_existing_text_file() {
        let dir = scratch("desc-keep");
        let dir_text = dir.to_string_lossy().into_owned();
        std::fs::write(dir.join("video.txt"), b"user text").unwrap();
        let before = descriptions_snapshot(&dir_text);
        std::fs::write(dir.join("video.description"), b"fresh description").unwrap();
        let renamed = rename_fresh_descriptions(&dir_text, &before);
        assert!(renamed.is_empty());
        assert_eq!(std::fs::read(dir.join("video.txt")).unwrap(), b"user text");
        assert_eq!(
            std::fs::read(dir.join("video.description")).unwrap(),
            b"fresh description"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// P34: an uppercase .DESCRIPTION from another tool renames like
    /// yt-dlp's lowercase output.
    #[test]
    fn rename_descriptions_takes_an_uppercase_extension() {
        let dir = scratch("desc-upper");
        let dir_text = dir.to_string_lossy().into_owned();
        std::fs::write(dir.join("notes.DESCRIPTION"), b"fresh").unwrap();
        let renamed = rename_descriptions(&dir_text);
        assert_eq!(renamed, 1);
        assert_eq!(std::fs::read(dir.join("notes.txt")).unwrap(), b"fresh");
        assert!(!dir.join("notes.DESCRIPTION").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clean_partials_removes_fresh_part_and_ytdl_only() {
        let dir = scratch("clean");
        let dir_text = dir.to_string_lossy().into_owned();
        std::fs::write(dir.join("a.part"), b"x").unwrap();
        std::fs::write(dir.join("b.f137.mp4.part-Frag3"), b"x").unwrap();
        std::fs::write(dir.join("c.ytdl"), b"x").unwrap();
        std::fs::write(dir.join("keep.txt"), b"x").unwrap();
        std::fs::create_dir(dir.join("d.part")).unwrap();

        let mut removed = clean_partials(&dir_text, now_secs() - 60.0, 5.0);
        removed.sort();
        assert_eq!(
            removed,
            vec![
                "a.part".to_string(),
                "b.f137.mp4.part-Frag3".to_string(),
                "c.ytdl".to_string()
            ]
        );
        assert!(dir.join("keep.txt").exists());
        assert!(dir.join("d.part").is_dir(), "a directory is never unlinked");
        // the slack gate: nothing is fresh for a future `since`
        std::fs::write(dir.join("late.part"), b"x").unwrap();
        assert!(clean_partials(&dir_text, now_secs() + 60.0, 5.0).is_empty());
        assert!(clean_partials(&format!("{dir_text}/gone"), now_secs(), 5.0).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn drop_temp_dir_force_removes_a_work_folder_with_contents() {
        // FR-11 amendment 2026-10-16c: every native run end removes the
        // work folder with whatever it holds
        let dir = scratch("forcedrop");
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let work = out.join(resolve::TEMP_DIR_NAME);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("v.mp4.part"), b"fresh partial").unwrap();
        let mut s = config::defaults();
        config::set(
            &mut s,
            "output_dir",
            Value::Str(out.to_string_lossy().into_owned()),
        );
        let root = dir.to_string_lossy().into_owned();
        drop_temp_dir_force(&s, None, &root);
        assert!(!work.exists(), "contents and all");
        // a missing folder is quiet
        drop_temp_dir_force(&s, None, &root);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// P30: a shape abort is a run end like every other - the work
    /// folder and its intermediates are gone and the rc stays 1.
    #[test]
    fn shape_abort_removes_the_work_folder() {
        let dir = scratch("shapeabort");
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let work = out.join(resolve::TEMP_DIR_NAME);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("v.mp4.part"), b"fresh partial").unwrap();
        let mut s = config::defaults();
        config::set(
            &mut s,
            "output_dir",
            Value::Str(out.to_string_lossy().into_owned()),
        );
        let root = dir.to_string_lossy().into_owned();
        assert_eq!(shape_abort(ShapeKind::TypeError, &s, None, &root), 1);
        assert!(!work.exists(), "no temp intermediates survive the abort");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sub_code_matches_the_python_rules() {
        assert_eq!(sub_code("video.en.vtt"), "en");
        assert_eq!(sub_code("video.en-GB.vtt"), "en-GB");
        assert_eq!(sub_code("video.srt"), "video.srt");
        assert_eq!(sub_code("/out/video.en.vtt"), "en");
        assert_eq!(sub_code("a.b.c"), "b");
        assert_eq!(sub_code(".vtt"), ".vtt");
    }

    #[test]
    fn partial_subtitle_pass_keeps_the_files_it_wrote() {
        let codes = vec!["en".to_string()];
        let lines = sub_partial_lines(&codes, Some("HTTP Error 429: Too Many Requests"));
        assert_eq!(lines[0], "subtitles - en");
        assert_eq!(
            lines[1],
            "subtitle error - the subtitle api answered 429 too many requests"
        );
        // no file written: the hard failure lines own the verdict
        assert!(sub_partial_lines(&[], Some("HTTP Error 429")).is_empty());
        // an unclassified error keeps the file verdict and drops the reason
        assert_eq!(
            sub_partial_lines(&codes, Some("SOMETHING ODD")),
            vec!["subtitles - en".to_string()]
        );
    }

    struct ScriptedHandle {
        polls: std::collections::VecDeque<Option<i64>>,
    }

    impl ChildHandle for ScriptedHandle {
        fn poll(&mut self) -> Option<i64> {
            self.polls.pop_front().unwrap_or(Some(0))
        }
        fn wait(&mut self) -> i64 {
            0
        }
        fn pid(&self) -> u32 {
            4242
        }
    }

    struct ScriptedWatch {
        hits: std::collections::VecDeque<bool>,
    }

    impl EscapeWatch for ScriptedWatch {
        fn escape_hit(&mut self) -> bool {
            self.hits.pop_front().unwrap_or(false)
        }
    }

    /// A runtime whose offered-track probe never finishes on its own, so
    /// the escape or interrupt branch ends it.
    fn probe_rt(escape: bool, interrupted: bool) -> RunRt {
        RunRt {
            spawn: Box::new(|_binary, _opts| {
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(Vec::new())),
                    stderr: Box::new(std::io::Cursor::new(Vec::new())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![None].into(),
                    }),
                })
            }),
            watch: Box::new(move || {
                Box::new(ScriptedWatch {
                    hits: if escape {
                        vec![true].into()
                    } else {
                        std::collections::VecDeque::new()
                    },
                }) as Box<dyn EscapeWatch>
            }),
            kill: Box::new(|_child| {}),
            interrupted: Box::new(move || interrupted),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        }
    }

    #[test]
    fn offered_probe_reports_escape_and_cancel_separately() {
        let mut escape = probe_rt(true, false);
        assert!(matches!(
            probe_offered_tracks("yt-dlp", "u", &mut escape),
            OfferProbe::Stopped(StopKind::Escape)
        ));
        let mut cancel = probe_rt(false, true);
        assert!(matches!(
            probe_offered_tracks("yt-dlp", "u", &mut cancel),
            OfferProbe::Stopped(StopKind::Interrupt)
        ));
    }

    /// P33: a probe that cannot spawn names the failure instead of
    /// reading as an empty offer.
    #[test]
    fn offered_probe_names_a_spawn_failure() {
        let mut rt = RunRt {
            spawn: Box::new(
                |_binary: &str, _opts: &[String]| -> std::io::Result<Spawned> {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "no yt-dlp",
                    ))
                },
            ),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                }) as Box<dyn EscapeWatch>
            }),
            kill: Box::new(|_child| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        match probe_offered_tracks("yt-dlp", "u", &mut rt) {
            OfferProbe::Failed(msg) => {
                assert_eq!(msg, "could not start yt-dlp: no yt-dlp");
            }
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    /// A reader whose every read fails (P33 pump error).
    struct FailingReader;

    impl std::io::Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "pipe broke",
            ))
        }
    }

    impl std::io::BufRead for FailingReader {
        fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
            Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "pipe broke",
            ))
        }

        fn consume(&mut self, _amt: usize) {}
    }

    /// P33: a pump read error lands in the run's error text on either
    /// pipe instead of breaking the pump silently.
    #[test]
    fn a_pump_read_error_is_appended_to_the_run_error() {
        for stdout_fails in [true, false] {
            let mut rt = RunRt {
                spawn: Box::new(move |_binary, _opts| {
                    let stdout: Box<dyn std::io::BufRead + Send> = if stdout_fails {
                        Box::new(FailingReader)
                    } else {
                        Box::new(std::io::Cursor::new(Vec::new()))
                    };
                    let stderr: Box<dyn std::io::BufRead + Send> = if stdout_fails {
                        Box::new(std::io::Cursor::new(Vec::new()))
                    } else {
                        Box::new(FailingReader)
                    };
                    Ok(Spawned {
                        stdout,
                        stderr,
                        child: Box::new(ScriptedHandle {
                            polls: vec![Some(3)].into(),
                        }),
                    })
                }),
                watch: Box::new(|| {
                    Box::new(ScriptedWatch {
                        hits: Vec::new().into(),
                    }) as Box<dyn EscapeWatch>
                }),
                kill: Box::new(|_child| {}),
                interrupted: Box::new(|| false),
                sleep_frame: Box::new(|| {}),
                interrupt_scope: None,
            };
            let (rc, stopped, err, _codes) = run_download("yt-dlp", &[], None, false, &mut rt);
            assert_eq!((rc, stopped), (3, false));
            assert_eq!(err, "read error: pipe broke", "stdout_fails={stdout_fails}");
        }
    }

    type KillFlag = std::rc::Rc<std::cell::Cell<i64>>;

    /// Recorded spawn calls: (binary, argv).
    type SpawnCalls = Arc<Mutex<Vec<(String, Vec<String>)>>>;

    #[allow(clippy::too_many_arguments)]
    fn scripted_run(
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        polls: Vec<Option<i64>>,
        hits: Vec<bool>,
        interrupted: bool,
        stage: Option<&Stage>,
        use_color: bool,
        kill_count: KillFlag,
    ) -> (i64, bool, String, Vec<String>) {
        let mut rt = RunRt {
            spawn: Box::new(move |_binary, _opts| {
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.clone())),
                    stderr: Box::new(std::io::Cursor::new(stderr.clone())),
                    child: Box::new(ScriptedHandle {
                        polls: polls.clone().into(),
                    }),
                })
            }),
            watch: Box::new(move || {
                Box::new(ScriptedWatch {
                    hits: hits.clone().into(),
                }) as Box<dyn EscapeWatch>
            }),
            kill: Box::new(move |_child| kill_count.set(kill_count.get() + 1)),
            interrupted: Box::new(move || interrupted),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        run_download("yt-dlp", &[], stage, use_color, &mut rt)
    }

    #[test]
    fn run_download_scrapes_output_and_picks_the_error_line() {
        let stdout = b"[download] Destination: out/video.mp4\n\
                       [download]   5.0% of 1.50MiB at 2.34MiB/s ETA 00:12\n\
                       Writing video subtitles to: out/video.en-GB.vtt\n";
        let stderr = b"one\ntwo\nthree\nfour\nfive\nsix\nERROR: the real failure\nseven\n";
        let kill_count = std::rc::Rc::new(std::cell::Cell::new(0));
        let stage = Stage::new(
            "downloading (escape to stop)",
            Vec::new(),
            0.0,
            vec![(".".to_string(), 214)],
            false,
            std::sync::Arc::new(std::sync::Mutex::new(crate::tty::StdoutOut::new())),
        );
        let (rc, stopped, err, codes) = scripted_run(
            stdout.to_vec(),
            stderr.to_vec(),
            vec![None, Some(3)],
            vec![],
            false,
            Some(&stage),
            false,
            kill_count.clone(),
        );
        assert_eq!((rc, stopped), (3, false));
        // the tail keeps six lines: "three" onward; the ERROR line wins
        assert_eq!(err, "ERROR: the real failure");
        assert_eq!(codes, vec!["en-GB".to_string()]);
        // the live text is the last non-Destination progress body
        assert_eq!(
            stage.live().as_deref(),
            Some("5.0% of 1.50MiB at 2.34MiB/s ETA 00:12")
        );
        // the Destination line feeds the title line, not the progress line
        assert_eq!(stage.title().as_deref(), Some("video"));
        assert_eq!(kill_count.get(), 0);
    }

    /// P27: both pump completions are awaited under one deadline;
    /// prompt senders answer their values, held senders answer empty
    /// within the bound instead of a second sequential wait.
    #[test]
    fn drain_pumps_awaits_both_completions_under_one_deadline() {
        let (out_tx, out_rx) = mpsc::channel::<(Vec<String>, Option<String>)>();
        let (err_tx, err_rx) = mpsc::channel::<Vec<String>>();
        out_tx.send((vec!["en".to_string()], None)).unwrap();
        err_tx.send(vec!["tail".to_string()]).unwrap();
        let ((codes, read_err), tail) = drain_pumps(&out_rx, &err_rx, Duration::from_millis(50));
        assert_eq!(codes, vec!["en".to_string()]);
        assert_eq!(read_err, None);
        assert_eq!(tail, vec!["tail".to_string()]);

        let (out_tx, out_rx) = mpsc::channel::<(Vec<String>, Option<String>)>();
        let (err_tx, err_rx) = mpsc::channel::<Vec<String>>();
        let started = std::time::Instant::now();
        let ((codes, read_err), tail) = drain_pumps(&out_rx, &err_rx, Duration::from_millis(50));
        assert!(codes.is_empty() && read_err.is_none() && tail.is_empty());
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "one shared 50 ms bound, not two"
        );
        drop((out_tx, err_tx));
    }

    /// A reader held open past the kill (a grandchild inheriting the
    /// pipe): fill_buf blocks until the test releases it.
    struct HeldReader(std::sync::Arc<std::sync::atomic::AtomicBool>);

    impl std::io::Read for HeldReader {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            while !self.0.load(std::sync::atomic::Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(0)
        }
    }

    impl std::io::BufRead for HeldReader {
        fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
            while !self.0.load(std::sync::atomic::Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(&[])
        }

        fn consume(&mut self, _amt: usize) {}
    }

    /// P27: a stopped run joins its pumps through the completion
    /// signal and still returns within the bound when a pipe is held
    /// open; the kill ran exactly once.
    #[test]
    fn a_stopped_run_returns_within_the_bound_with_a_held_pipe() {
        let released = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let out_rel = released.clone();
        let err_rel = released.clone();
        let kill_count = std::rc::Rc::new(std::cell::Cell::new(0));
        let kills = kill_count.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |_binary, _opts| {
                Ok(Spawned {
                    stdout: Box::new(HeldReader(out_rel.clone())),
                    stderr: Box::new(HeldReader(err_rel.clone())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![None].into(),
                    }),
                })
            }),
            watch: Box::new(move || {
                Box::new(ScriptedWatch {
                    hits: vec![true].into(),
                }) as Box<dyn EscapeWatch>
            }),
            kill: Box::new(move |_child| kills.set(kills.get() + 1)),
            interrupted: Box::new(move || false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let started = std::time::Instant::now();
        let (rc, stopped, _err, _codes) = run_download("yt-dlp", &[], None, false, &mut rt);
        let elapsed = started.elapsed();
        released.store(true, std::sync::atomic::Ordering::SeqCst);
        assert_eq!((rc, stopped), (-1, true));
        assert_eq!(kill_count.get(), 1, "the kill ran exactly once");
        assert!(
            elapsed < Duration::from_secs(6),
            "returned within the pump bound despite the held pipe: {elapsed:?}"
        );
    }

    /// A runtime recording its poll ticks, for the P28 pause slices.
    fn pause_rt(
        hits: Vec<bool>,
        interrupt_on_call: Option<usize>,
        sleeps: Arc<Mutex<i64>>,
    ) -> RunRt {
        let calls = std::rc::Rc::new(std::cell::Cell::new(0usize));
        RunRt {
            spawn: Box::new(|_binary, _opts| {
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(Vec::new())),
                    stderr: Box::new(std::io::Cursor::new(Vec::new())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(0)].into(),
                    }),
                })
            }),
            watch: Box::new(move || {
                Box::new(ScriptedWatch {
                    hits: hits.clone().into(),
                }) as Box<dyn EscapeWatch>
            }),
            kill: Box::new(|_child| {}),
            interrupted: Box::new(move || {
                let n = calls.get();
                calls.set(n + 1);
                interrupt_on_call.is_some_and(|k| n >= k)
            }),
            sleep_frame: Box::new(move || {
                *sleeps.lock().unwrap() += 1;
            }),
            interrupt_scope: None,
        }
    }

    /// P28: the pause runs its 100 poll ticks undisturbed, and a stop
    /// (escape or Ctrl+C) ends it before the next tick.
    #[test]
    fn rate_limit_pause_polls_escape_and_interrupt() {
        let sleeps = Arc::new(Mutex::new(0));
        let mut rt = pause_rt(vec![], None, sleeps.clone());
        assert!(pause_rate_limited(&mut rt).is_none());
        assert_eq!(*sleeps.lock().unwrap(), 100);

        let sleeps = Arc::new(Mutex::new(0));
        let mut rt = pause_rt(vec![true], None, sleeps.clone());
        assert!(matches!(
            pause_rate_limited(&mut rt),
            Some(StopKind::Escape)
        ));
        assert_eq!(*sleeps.lock().unwrap(), 0);

        let sleeps = Arc::new(Mutex::new(0));
        let mut rt = pause_rt(vec![], Some(2), sleeps.clone());
        assert!(matches!(
            pause_rate_limited(&mut rt),
            Some(StopKind::Interrupt)
        ));
        assert_eq!(*sleeps.lock().unwrap(), 2);
    }

    /// P03: one 5 MiB single line is kept to the pump cap, and the
    /// following normal line still parses.
    #[test]
    fn a_capped_line_read_bounds_one_line_and_keeps_the_next() {
        let mut data = vec![b'x'; 5 * 1024 * 1024];
        data.push(b'\n');
        data.extend_from_slice(b"next\n");
        let mut reader: Box<dyn std::io::BufRead + Send> = Box::new(std::io::Cursor::new(data));
        let mut buf: Vec<u8> = Vec::new();
        assert!(run::read_line_capped(&mut *reader, &mut buf, run::MAX_PUMP_LINE).unwrap());
        assert_eq!(buf.len(), run::MAX_PUMP_LINE);
        assert!(run::read_line_capped(&mut *reader, &mut buf, run::MAX_PUMP_LINE).unwrap());
        assert_eq!(buf, b"next\n");
        assert!(!run::read_line_capped(&mut *reader, &mut buf, run::MAX_PUMP_LINE).unwrap());
    }

    #[test]
    fn a_five_mib_pumped_line_does_not_swallow_the_next_line() {
        let mut stdout = vec![b'x'; 5 * 1024 * 1024];
        stdout.push(b'\n');
        stdout.extend_from_slice(b"Writing video subtitles to: out/video.en.vtt\n");
        let kill_count = std::rc::Rc::new(std::cell::Cell::new(0));
        let (rc, stopped, _err, codes) = scripted_run(
            stdout,
            Vec::new(),
            vec![Some(0)],
            vec![],
            false,
            None,
            false,
            kill_count.clone(),
        );
        assert_eq!((rc, stopped), (0, false));
        assert_eq!(codes, vec!["en".to_string()]);
    }

    /// P05: pumped progress text carrying an OSC escape paints with
    /// the control bytes stripped and its unicode kept.
    #[test]
    fn pumped_progress_text_paints_without_controls() {
        let kill_count = std::rc::Rc::new(std::cell::Cell::new(0));
        let stage = Stage::new(
            "downloading (escape to stop)",
            Vec::new(),
            0.0,
            vec![(".".to_string(), 214)],
            false,
            std::sync::Arc::new(std::sync::Mutex::new(crate::tty::StdoutOut::new())),
        );
        let stdout = b"[download]  5.0% of 1.50MiB\x1b]52;c;evil\x07 at 2.34MiB/s ETA 00:12\n";
        let (rc, stopped, _err, _codes) = scripted_run(
            stdout.to_vec(),
            Vec::new(),
            vec![Some(0)],
            vec![],
            false,
            Some(&stage),
            false,
            kill_count.clone(),
        );
        assert_eq!((rc, stopped), (0, false));
        let live = stage.live().unwrap_or_default();
        assert!(!live.contains('\x1b'), "no ESC in live text: {live:?}");
        assert!(!live.contains('\x07'), "no BEL in live text: {live:?}");
        assert!(
            live.contains("5.0%"),
            "the progress sample survives: {live:?}"
        );
    }

    /// The title line comes from the Destination path: the extension and
    /// the `.fNNN` stream suffix are dropped, so both streams of a merge
    /// answer the same name; other bodies keep feeding the progress line.
    #[test]
    fn destination_title_reads_the_media_name() {
        assert_eq!(
            destination_title("Destination: out/My Video [abc].f137.mp4").as_deref(),
            Some("My Video [abc]")
        );
        assert_eq!(
            destination_title("Destination: C:\\dl\\A.B.f251.webm").as_deref(),
            Some("A.B")
        );
        assert_eq!(
            destination_title("Destination: out/Title.mp4").as_deref(),
            Some("Title")
        );
        assert_eq!(destination_title("Destination:"), None);
        assert_eq!(destination_title("  12.0% of 1MiB"), None);
        // console-safe like every other yt-dlp line (NFR-6)
        assert_eq!(
            destination_title("Destination: out/Caf\u{e9} \u{2014} live.mp4").as_deref(),
            Some("Caf? - live")
        );
    }

    #[test]
    fn run_download_falls_back_to_the_last_stderr_line() {
        let kill_count = std::rc::Rc::new(std::cell::Cell::new(0));
        let (rc, stopped, err, codes) = scripted_run(
            b"[download] Destination: out/video.mp4\n".to_vec(),
            b"alpha\nbeta\n".to_vec(),
            vec![Some(1)],
            vec![],
            false,
            None,
            false,
            kill_count.clone(),
        );
        assert_eq!((rc, stopped), (1, false));
        assert_eq!(err, "beta");
        assert!(codes.is_empty());
        // without a stage nothing is published (python's stage is not None
        // guard) and Destination lines are suppressed
    }

    #[test]
    fn run_download_escape_and_cancel_kill_the_tree() {
        let kill_count = std::rc::Rc::new(std::cell::Cell::new(0));
        let (rc, stopped, err, codes) = scripted_run(
            b"".to_vec(),
            b"".to_vec(),
            vec![None, None],
            vec![true],
            false,
            None,
            false,
            kill_count.clone(),
        );
        assert_eq!((rc, stopped, err.as_str(), codes.len()), (-1, true, "", 0));
        assert_eq!(kill_count.get(), 1);

        let kill_count2 = std::rc::Rc::new(std::cell::Cell::new(0));
        let (rc2, stopped2, err2, _) = scripted_run(
            b"".to_vec(),
            b"".to_vec(),
            vec![None],
            vec![],
            true,
            None,
            false,
            kill_count2.clone(),
        );
        assert_eq!((rc2, stopped2, err2.as_str()), (-1, false, "cancelled"));
        assert_eq!(kill_count2.get(), 1);
    }

    #[test]
    fn run_download_colors_live_text_only_with_use_color() {
        let kill_count = std::rc::Rc::new(std::cell::Cell::new(0));
        let stdout = b"[download]  9.94MiB/s at ETA 00:12\n";
        let stage = Stage::new(
            "downloading",
            Vec::new(),
            0.0,
            vec![(".".to_string(), 214)],
            false,
            std::sync::Arc::new(std::sync::Mutex::new(crate::tty::StdoutOut::new())),
        );
        let _ = scripted_run(
            stdout.to_vec(),
            b"".to_vec(),
            vec![Some(0)],
            vec![],
            false,
            Some(&stage),
            true,
            kill_count.clone(),
        );
        let expected = crate::term::color_progress("9.94MiB/s at ETA 00:12");
        assert_eq!(stage.live().as_deref(), Some(expected.as_str()));
    }

    /// FR-20: the stripper pass over a scripted srtstripper spawn - the
    /// PASS line's path is reported, the download text stays plain.
    /// The binary comes from `bin/`, which is what a bundle ships.
    #[test]
    fn strip_subtitles_reports_the_stripped_files() {
        let mut world = InstallWorld::new("strip-hit", "linux");
        std::fs::create_dir_all(resolve::py_path_join(&world.dir, "out")).unwrap();
        let outdir = resolve::py_path_join(&world.dir, "out");
        let before = srtstripper::subs_snapshot(&outdir);
        let sub = resolve::py_path_join(&outdir, "video.en.srt");
        std::fs::write(&sub, b"1\n00:00:00,000 --> 00:00:01,000\nhi\n").unwrap();
        let bin_path = resolve::py_path_join(&world.bin_dir, "srtstripper");
        std::fs::write(&bin_path, b"fake").unwrap();
        let expect_args = vec![sub.clone()];
        let pass_path = resolve::py_path_join(&outdir, "video.en - alpha.txt");
        let pass_for_spawn = pass_path.clone();
        let lines = Arc::clone(&world.lines);
        let mut s = config::defaults();
        config::set(&mut s, "srt_stripper", Value::Bool(true));
        let sink = world.sink();
        let mut rt = RunRt {
            spawn: Box::new(move |binary, args| {
                assert_eq!(binary, bin_path);
                assert_eq!(args, expect_args, "text takes no flag");
                std::fs::write(&pass_for_spawn, b"stripped text\n").unwrap();
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(
                        format!(
                            "PASS: mode=default, wrote 1 lines from 3 input lines -> {pass_for_spawn}\n"
                        )
                        .into_bytes(),
                    )),
                    stderr: Box::new(std::io::Cursor::new(Vec::new())),
                    child: Box::new(ScriptedHandle { polls: Vec::new().into() }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        with_ctx!(&mut world, sink, |ctx| {
            strip_subtitles(&s, &mut ctx, &outdir, &before, &mut rt);
        });
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains(&format!("srt timecode stripper - {pass_path}")),
            "the verdict names the stage and the file: {printed}"
        );
    }

    /// FR-20: no binary found - one report line, still not an error.
    #[test]
    fn strip_subtitles_reports_a_missing_binary() {
        let mut world = InstallWorld::new("strip-miss", "linux");
        std::fs::create_dir_all(resolve::py_path_join(&world.dir, "out")).unwrap();
        let outdir = resolve::py_path_join(&world.dir, "out");
        let before = srtstripper::subs_snapshot(&outdir);
        let sub = resolve::py_path_join(&outdir, "video.en.srt");
        std::fs::write(&sub, b"1\n").unwrap();
        let lines = Arc::clone(&world.lines);
        let mut s = config::defaults();
        config::set(&mut s, "srt_stripper", Value::Bool(true));
        let sink = world.sink();
        let mut rt = RunRt {
            spawn: Box::new(|_binary, _args| {
                panic!("no spawn when the binary is missing");
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        with_ctx!(&mut world, sink, |ctx| {
            strip_subtitles(&s, &mut ctx, &outdir, &before, &mut rt);
        });
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("srt timecode stripper - not found (bin/ or PATH)"),
            "{printed}"
        );
    }

    /// FR-20: the setting off does nothing, and subs off never reach the
    /// stripper (that gate sits in do_download, asserted here for the fn).
    #[test]
    fn strip_subtitles_is_silent_when_off() {
        let mut world = InstallWorld::new("strip-off", "linux");
        std::fs::create_dir_all(resolve::py_path_join(&world.dir, "out")).unwrap();
        let outdir = resolve::py_path_join(&world.dir, "out");
        let before = srtstripper::subs_snapshot(&outdir);
        let sub = resolve::py_path_join(&outdir, "video.en.srt");
        std::fs::write(&sub, b"1\n").unwrap();
        let lines = Arc::clone(&world.lines);
        let s = config::defaults();
        let sink = world.sink();
        let mut rt = RunRt {
            spawn: Box::new(|_binary, _args| {
                panic!("no spawn when the stripper is off");
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        with_ctx!(&mut world, sink, |ctx| {
            strip_subtitles(&s, &mut ctx, &outdir, &before, &mut rt);
        });
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            !printed.contains("srt timecode stripper"),
            "no stage line when off: {printed}"
        );
    }

    /// FR-22: the summary grab runs the subtitle pass, strips the fresh
    /// files in text mode whatever the strip settings say, and never
    /// starts a sound download.
    /// FR-9 fallback: a configured language that writes no file (the
    /// generated translation 429) is retried once in the video language.
    #[test]
    fn do_download_retries_in_the_video_language_when_no_file_lands() {
        let mut world = InstallWorld::new("sub-fallback", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        let lines = Arc::clone(&world.lines);
        let sub_path = resolve::py_path_join(&outdir, "video.de.srt");
        let calls: SpawnCalls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let written = sub_path.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                seen.lock()
                    .unwrap()
                    .push((binary.to_string(), args.to_vec()));
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--print") {
                    ("de\nNA\nNA\n".to_string(), String::new(), 0)
                } else if args.iter().any(|a| a.contains("de(?:-[A-Z]{2})")) {
                    std::fs::write(&written, b"1\n").unwrap();
                    (
                        format!("Writing video subtitles to: {written}\n"),
                        String::new(),
                        0,
                    )
                } else if has("--write-subs") {
                    (
                        String::new(),
                        "ERROR: Unable to download video subtitles for 'en': \
                         HTTP Error 429: Too Many Requests\n"
                            .to_string(),
                        1,
                    )
                } else {
                    (String::new(), String::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr.into_bytes())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_download(&s, "https://x/y", &mut ctx, &mut rt)
        });
        assert_eq!(rc, 0);
        let calls = calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 4, "en pass, probe, de pass, media: {calls:?}");
        assert!(calls[0].1.iter().any(|a| a.contains("en(?:")));
        assert!(calls[1].1.iter().any(|a| a == "--print"));
        assert!(calls[2].1.iter().any(|a| a.contains("de(?:")));
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("subtitle fallback - video language de"),
            "{printed}"
        );
        assert!(printed.contains("subtitles - de"), "{printed}");
    }

    /// FR-9 fallback walk: when the requested language fails and the video
    /// language is the same track, the next offered native track is tried
    /// automatically - no prompt, one notice line per try.
    #[test]
    fn do_download_walks_offered_tracks_when_the_requested_language_fails() {
        let mut world = InstallWorld::new("sub-offer", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        let lines = Arc::clone(&world.lines);
        let sub_path = resolve::py_path_join(&outdir, "video.es.srt");
        let calls: SpawnCalls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let written = sub_path.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                seen.lock()
                    .unwrap()
                    .push((binary.to_string(), args.to_vec()));
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--print") {
                    ("en\nes\nen\n".to_string(), String::new(), 0)
                } else if args.iter().any(|a| a.contains("es(?:-[A-Z]{2})")) {
                    std::fs::write(&written, b"1\n").unwrap();
                    (
                        format!("Writing video subtitles to: {written}\n"),
                        String::new(),
                        0,
                    )
                } else if has("--write-subs") {
                    (
                        String::new(),
                        "ERROR: Unable to download video subtitles for 'en': \
                         HTTP Error 429: Too Many Requests\n"
                            .to_string(),
                        1,
                    )
                } else {
                    (String::new(), String::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr.into_bytes())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_download(&s, "https://x/y", &mut ctx, &mut rt)
        });
        assert_eq!(rc, 0);
        let calls = calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 4, "en pass, probe, es pass, media: {calls:?}");
        assert!(calls[0].1.iter().any(|a| a.contains("en(?:")));
        assert!(calls[1].1.iter().any(|a| a == "--print"));
        assert!(calls[2].1.iter().any(|a| a.contains("es(?:")));
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("subtitle fallback - offered track es"),
            "{printed}"
        );
        assert!(printed.contains("subtitles - es"), "{printed}");
    }

    /// P28 walk: the requested track and the first fallback (de) fail
    /// with `err_line`; the second fallback (es) writes its file.
    /// Returns (rc, spawn calls, poll ticks slept).
    fn fallback_walk_run(name: &str, err_line: &str) -> (i32, Vec<(String, Vec<String>)>, i64) {
        let mut world = InstallWorld::new(name, "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        let sub_path = resolve::py_path_join(&outdir, "video.es.srt");
        let calls: SpawnCalls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let written = sub_path.clone();
        let err_text = err_line.to_string();
        let sleeps: Arc<Mutex<i64>> = Arc::new(Mutex::new(0));
        let ticks = sleeps.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                seen.lock()
                    .unwrap()
                    .push((binary.to_string(), args.to_vec()));
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--print") {
                    ("en\nde, es\nNA\n".to_string(), String::new(), 0)
                } else if args.iter().any(|a| a.contains("es(?:-[A-Z]{2})")) {
                    std::fs::write(&written, b"1\n").unwrap();
                    (
                        format!("Writing video subtitles to: {written}\n"),
                        String::new(),
                        0,
                    )
                } else if has("--write-subs") {
                    (String::new(), err_text.clone(), 1)
                } else {
                    (String::new(), String::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr.into_bytes())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(move || {
                *ticks.lock().unwrap() += 1;
            }),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_download(&s, "https://x/y", &mut ctx, &mut rt)
        });
        let calls = calls.lock().unwrap().clone();
        let slept = *sleeps.lock().unwrap();
        drop(world);
        (rc, calls, slept)
    }

    /// P28: a 429 from the first fallback try records one 100-tick
    /// pause before the second spawn.
    #[test]
    fn a_rate_limited_fallback_try_pauses_before_the_next_spawn() {
        let (rc, calls, slept) = fallback_walk_run(
            "sub-pause-429",
            "ERROR: Unable to download video subtitles for 'en': \
             HTTP Error 429: Too Many Requests\n",
        );
        assert_eq!(rc, 0);
        assert_eq!(calls.len(), 5, "en, probe, de, es, media: {calls:?}");
        assert!(calls[2].1.iter().any(|a| a.contains("de(?:")));
        assert!(calls[3].1.iter().any(|a| a.contains("es(?:")));
        assert_eq!(slept, 100, "one pause of 100 poll ticks");
    }

    /// P28: a non-429 failure retries immediately, with no pause.
    #[test]
    fn a_non_rate_limited_fallback_try_retries_immediately() {
        let (rc, calls, slept) = fallback_walk_run(
            "sub-pause-other",
            "ERROR: Unable to download video subtitles for 'en': Connection refused\n",
        );
        assert_eq!(rc, 0);
        assert_eq!(calls.len(), 5, "en, probe, de, es, media: {calls:?}");
        assert!(calls[3].1.iter().any(|a| a.contains("es(?:")));
        assert_eq!(slept, 0, "no pause after a non-429 failure");
    }

    /// P29 walk: one subtitle pass under a scripted Ctrl+C. With
    /// `after_first_spawn` the flag rises only once the pass spawn is
    /// recorded (the pass itself ends normally); otherwise it is set
    /// from the start and the pass polls never finish. Returns
    /// (rc, spawn calls, printed lines).
    fn cancelled_pass_run(
        name: &str,
        summary: bool,
        after_first_spawn: bool,
    ) -> (i32, Vec<(String, Vec<String>)>, String) {
        let mut world = InstallWorld::new(name, "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        let calls: SpawnCalls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let seen2 = Arc::clone(&calls);
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                seen.lock()
                    .unwrap()
                    .push((binary.to_string(), args.to_vec()));
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, _rc, polls) = if has("--write-subs") {
                    (
                        String::new(),
                        "ERROR: HTTP Error 429: Too Many Requests\n".to_string(),
                        1,
                        vec![Some(1)],
                    )
                } else {
                    (String::new(), String::new(), 0, vec![Some(0)])
                };
                let polls = if after_first_spawn { polls } else { vec![None] };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr.into_bytes())),
                    child: Box::new(ScriptedHandle {
                        polls: polls.into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(move || {
                if after_first_spawn {
                    !seen2.lock().unwrap().is_empty()
                } else {
                    true
                }
            }),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            if summary {
                do_summary(&s, "https://x/y", &mut ctx, &mut rt)
            } else {
                do_download(&s, "https://x/y", &mut ctx, &mut rt)
            }
        });
        let calls = calls.lock().unwrap().clone();
        let printed = lines.lock().unwrap().join("\n");
        (rc, calls, printed)
    }

    /// P29: a Ctrl+C during the subtitle pass ends the download with
    /// the cancelled verdict and no fallback or media spawn.
    #[test]
    fn a_cancelled_subtitle_pass_stops_the_download() {
        let (rc, calls, printed) = cancelled_pass_run("cancel-sub", false, false);
        assert_eq!(rc, -1);
        assert_eq!(calls.len(), 1, "only the subtitle pass: {calls:?}");
        assert!(printed.contains("subtitles - cancelled"), "{printed}");
        assert!(!printed.contains("fallback"), "{printed}");
    }

    /// P29: Ctrl+C raised after the pass but before the retry walk
    /// makes zero fallback spawns - the probe never spawns.
    #[test]
    fn an_interrupt_before_the_probe_makes_no_fallback_spawn() {
        let (rc, calls, printed) = cancelled_pass_run("cancel-entry", false, true);
        assert_eq!(rc, -1);
        assert_eq!(calls.len(), 1, "only the subtitle pass: {calls:?}");
        assert!(printed.contains("subtitles - cancelled"), "{printed}");
    }

    /// P29: a cancelled summary pass returns -1 and never shows the
    /// audio-only prompt.
    #[test]
    fn a_cancelled_summary_pass_shows_no_audio_prompt() {
        let (rc, calls, printed) = cancelled_pass_run("cancel-summary", true, false);
        assert_eq!(rc, -1);
        assert_eq!(calls.len(), 1, "only the subtitle pass: {calls:?}");
        assert!(printed.contains("summary - cancelled"), "{printed}");
        assert!(
            !printed.contains("audio only for transcribing"),
            "{printed}"
        );
    }

    /// P31: a pass that wrote one file with no scraped stdout codes
    /// prints the downloaded-tracks line derived from the file on
    /// disk (plus the classified reason), never "none available".
    #[test]
    fn a_file_without_scraped_codes_prints_the_downloaded_line() {
        let mut world = InstallWorld::new("sub-nocodes", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        let lines = Arc::clone(&world.lines);
        let sub_path = resolve::py_path_join(&outdir, "video.en.srt");
        let calls: SpawnCalls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let written = sub_path.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                seen.lock()
                    .unwrap()
                    .push((binary.to_string(), args.to_vec()));
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--write-subs") {
                    // the file lands but the wording line never scrapes
                    std::fs::write(&written, b"1\n").unwrap();
                    (
                        String::new(),
                        "ERROR: HTTP Error 429: Too Many Requests\n".to_string(),
                        1,
                    )
                } else {
                    (String::new(), String::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr.into_bytes())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_download(&s, "https://x/y", &mut ctx, &mut rt)
        });
        assert_eq!(rc, 0);
        let calls = calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 2, "subtitle pass, media pass: {calls:?}");
        let printed = lines.lock().unwrap().join("\n");
        assert!(printed.contains("subtitles - en"), "{printed}");
        assert!(
            printed.contains("subtitle error - the subtitle api answered 429"),
            "{printed}"
        );
        assert!(!printed.contains("none available"), "{printed}");
        assert!(!printed.contains("could not download"), "{printed}");
    }

    /// P33: a probe exiting nonzero ends the walk with one
    /// probe-failure line and the pass verdict stands (the media pass
    /// still runs and answers the run).
    #[test]
    fn a_probe_exiting_nonzero_names_itself_in_the_walk() {
        let mut world = InstallWorld::new("sub-probefail", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        let lines = Arc::clone(&world.lines);
        let calls: SpawnCalls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                seen.lock()
                    .unwrap()
                    .push((binary.to_string(), args.to_vec()));
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--print") {
                    ("en\nde\nNA\n".to_string(), String::new(), 3)
                } else if has("--write-subs") {
                    (
                        String::new(),
                        "ERROR: HTTP Error 429: Too Many Requests\n".to_string(),
                        1,
                    )
                } else {
                    (String::new(), String::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr.into_bytes())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_download(&s, "https://x/y", &mut ctx, &mut rt)
        });
        assert_eq!(rc, 0, "the media pass verdict stands");
        let calls = calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 3, "subs pass, probe, media: {calls:?}");
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("subtitle fallback - probe failed: yt-dlp exited rc=3"),
            "{printed}"
        );
        assert!(
            !printed.contains("subtitle fallback - video language"),
            "{printed}"
        );
        assert!(
            !printed.contains("subtitle fallback - offered track"),
            "{printed}"
        );
    }

    #[test]
    fn do_summary_strips_text_before_any_sound() {
        let mut world = InstallWorld::new("summary-text", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "srtstripper"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        let sub = resolve::py_path_join(&outdir, "video.en.srt");
        let arg_sub = sub.clone();
        let outdir2 = outdir.clone();
        let calls: SpawnCalls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                seen.lock()
                    .unwrap()
                    .push((binary.to_string(), args.to_vec()));
                let (stdout, rc) = if binary.ends_with("srtstripper") {
                    let out = format!("{arg_sub} - text.txt");
                    std::fs::write(&out, b"stripped text\n").unwrap();
                    (
                        format!("PASS: mode=default, wrote 2 lines from 4 input lines -> {out}\n"),
                        0,
                    )
                } else {
                    if args.iter().any(|a| a == "--write-description") {
                        std::fs::write(
                            resolve::py_path_join(&outdir2, "video.description"),
                            "links and context\n",
                        )
                        .unwrap();
                    }
                    std::fs::write(&arg_sub, b"1\n").unwrap();
                    (String::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(Vec::new())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary(&s, "https://x/y", &mut ctx, &mut rt)
        });
        assert_eq!(rc, 0);
        let calls = calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 2, "subtitle pass + text stripper: {calls:?}");
        assert!(calls[0].0.ends_with(yt));
        assert!(calls[0].1.contains(&"--skip-download".to_string()));
        assert!(calls[1].0.ends_with("srtstripper"));
        assert_eq!(calls[1].1, vec![sub.clone()], "text mode takes no flag");
        let printed = lines.lock().unwrap().join("\n");
        assert!(printed.contains("summary - text ready"), "{printed}");
        assert!(printed.contains("summary - info field saved"), "{printed}");
        assert!(!printed.contains("sound only"), "{printed}");
        assert!(
            calls[0].1.contains(&"--write-description".to_string()),
            "the summary pass carries the info field: {:?}",
            calls[0].1
        );
        let info = resolve::py_path_join(&outdir, "video.txt");
        assert_eq!(
            std::fs::read_to_string(&info).unwrap(),
            "links and context\n",
            "the description lands as .txt"
        );
        assert!(
            !std::path::Path::new(&resolve::py_path_join(&outdir, "video.description")).exists()
        );
    }

    /// P04: a stripper PASS naming a file it never wrote is a failed
    /// strip - the summary takes the no-text path, not "text ready".
    #[test]
    fn a_pass_naming_a_missing_file_takes_the_no_text_path() {
        let mut world = InstallWorld::new("summary-pass-missing", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "srtstripper"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        let sub = resolve::py_path_join(&outdir, "video.en.srt");
        let arg_sub = sub.clone();
        let outdir2 = outdir.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                let (stdout, rc) = if binary.ends_with("srtstripper") {
                    // PASS for a file that is never written
                    (
                        format!(
                            "PASS: mode=default, wrote 2 lines from 4 input lines -> {arg_sub} - text.txt\n"
                        ),
                        0,
                    )
                } else {
                    if args.iter().any(|a| a == "--write-description") {
                        std::fs::write(
                            resolve::py_path_join(&outdir2, "video.description"),
                            "links and context\n",
                        )
                        .unwrap();
                    }
                    std::fs::write(&arg_sub, b"1\n").unwrap();
                    (String::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(Vec::new())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        world.reader = ScriptedReader::new(vec![ScriptItem::Line("no".to_string())]);
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary(&s, "https://x/y", &mut ctx, &mut rt)
        });
        assert_eq!(rc, 1);
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("srtstripper failed: PASS path is not a file"),
            "{printed}"
        );
        assert!(
            printed.contains("summary - no text, audio download skipped"),
            "{printed}"
        );
        assert!(!printed.contains("summary - text ready"), "{printed}");
    }

    /// FR-22: a summary that leaves no text asks before downloading audio
    /// only. A yes runs one sound-only pass: the configured audio format
    /// from a copy of the settings, so the stored playlist stays as it was.
    #[test]
    fn do_summary_asks_before_the_audio_only_pass() {
        let mut world = InstallWorld::new("summary-ask", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        let media = resolve::py_path_join(&outdir, "video.mp3");
        let calls: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let written = media.clone();
        let outdir2 = outdir.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |_binary: &str, args: &[String]| {
                let mut seen = seen.lock().unwrap();
                seen.push(args.to_vec());
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--print") {
                    ("NA\n".to_string(), Vec::new(), 0)
                } else if has("--write-subs") {
                    (
                        String::new(),
                        b"ERROR: no subtitles for that video\n".to_vec(),
                        1,
                    )
                } else {
                    if has("--write-description") {
                        std::fs::write(
                            resolve::py_path_join(&outdir2, "video.description"),
                            "links and context\n",
                        )
                        .unwrap();
                    }
                    std::fs::write(&written, b"audio").unwrap();
                    (String::new(), Vec::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr)),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        world.reader = ScriptedReader::new(vec![ScriptItem::Line("yes".to_string())]);
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary(&s, "https://x/y", &mut ctx, &mut rt)
        });
        assert_eq!(rc, 0);
        let calls = calls.lock().unwrap().clone();
        assert_eq!(
            calls.len(),
            3,
            "subtitle pass, language probe, sound only: {calls:?}"
        );
        let sound = &calls[2];
        assert!(sound.contains(&"-x".to_string()), "{sound:?}");
        assert!(sound.contains(&"--audio-format".to_string()), "{sound:?}");
        assert!(sound.contains(&"--no-playlist".to_string()), "{sound:?}");
        assert_eq!(
            config::get(&s, "run_mode"),
            None,
            "the stored settings carry no mode"
        );
        assert_eq!(config::get(&s, "playlist"), Some(&Value::Bool(false)));
        let printed = lines.lock().unwrap().join("\n");
        assert!(printed.contains("summary - sound saved"), "{printed}");
        assert!(printed.contains("video.mp3"), "{printed}");
        assert!(printed.contains("summary - info field saved"), "{printed}");
        assert!(!printed.contains("audio download skipped"), "{printed}");
        assert!(
            sound.contains(&"--write-description".to_string()),
            "the audio pass carries the info field: {sound:?}"
        );
        assert_eq!(
            std::fs::read_to_string(resolve::py_path_join(&outdir, "video.txt")).unwrap(),
            "links and context\n"
        );
    }

    /// FR-22: a no at the prompt ends the summary without an audio run;
    /// the clipboard `a` key remains the user's own route to the sound.
    #[test]
    fn do_summary_skips_the_audio_pass_on_no() {
        let mut world = InstallWorld::new("summary-no", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        let outdir2 = outdir.clone();
        let calls: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let mut rt = RunRt {
            spawn: Box::new(move |_binary: &str, args: &[String]| {
                seen.lock().unwrap().push(args.to_vec());
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--print") {
                    ("NA\n".to_string(), Vec::new(), 0)
                } else if has("--write-subs") {
                    std::fs::write(
                        resolve::py_path_join(&outdir2, "video.description"),
                        "links and context\n",
                    )
                    .unwrap();
                    (
                        String::new(),
                        b"ERROR: no subtitles for that video\n".to_vec(),
                        1,
                    )
                } else {
                    (String::new(), Vec::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr)),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        world.reader = ScriptedReader::new(vec![ScriptItem::Line("no".to_string())]);
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary(&s, "https://x/y", &mut ctx, &mut rt)
        });
        assert_eq!(rc, 1, "no summary text and no audio run");
        let calls = calls.lock().unwrap().clone();
        assert_eq!(
            calls.len(),
            2,
            "subtitle pass and language probe only: {calls:?}"
        );
        assert!(
            !calls.iter().any(|args| args.iter().any(|a| a == "-x")),
            "no audio download after no: {calls:?}"
        );
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("summary - no text, audio download skipped"),
            "{printed}"
        );
        assert!(!printed.contains("summary - sound saved"), "{printed}");
        assert_eq!(config::get(&s, "run_mode"), None);
        assert_eq!(
            std::fs::read_to_string(resolve::py_path_join(&outdir, "video.en - alpha.txt"))
                .unwrap(),
            "no subtitles available\n",
            "the no-subs run leaves the alpha cue"
        );
        assert!(
            std::path::Path::new(&resolve::py_path_join(&outdir, "video.txt")).exists(),
            "the description landed as .txt"
        );
    }

    /// The `-s` mode copies the stripped alpha and the description
    /// text into the copy folder (creating it) and leaves the
    /// originals in the downloads folder untouched.
    #[test]
    fn summary_list_copies_alpha_and_description_without_moving() {
        let mut world = InstallWorld::new("summary-copy", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "srtstripper"), b"x").unwrap();
        let lines = Arc::clone(&world.lines);
        let copy_to = resolve::py_path_join(&world.dir, "ws-copy");
        let sub = resolve::py_path_join(&outdir, "video.en.srt");
        let alpha = resolve::py_path_join(&outdir, "video.en - alpha.txt");
        let sub_for_yt = sub.clone();
        let alpha_for_strip = alpha.clone();
        let outdir2 = outdir.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                let (stdout, rc) = if binary.ends_with("srtstripper") {
                    std::fs::write(&alpha_for_strip, b"stripped text\n").unwrap();
                    (
                        format!(
                            "PASS: mode=default, wrote 2 lines from 4 input lines -> {alpha_for_strip}\n"
                        ),
                        0,
                    )
                } else {
                    if args.iter().any(|a| a == "--write-description") {
                        std::fs::write(
                            resolve::py_path_join(&outdir2, "video.description"),
                            "links and context\n",
                        )
                        .unwrap();
                    }
                    std::fs::write(&sub_for_yt, b"1\n").unwrap();
                    (String::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(Vec::new())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let copy_to_for_call = copy_to.clone();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary_list(
                &s,
                &["https://x/y".to_string()],
                &copy_to_for_call,
                &mut ctx,
                &mut rt,
            )
        });
        assert_eq!(rc, 0);
        let copied_alpha = resolve::py_path_join(&copy_to, "video.en - alpha.txt");
        assert_eq!(
            std::fs::read_to_string(&copied_alpha).unwrap(),
            "stripped text\n",
            "the copy folder was created and holds the alpha copy"
        );
        assert_eq!(
            std::fs::read_to_string(resolve::py_path_join(&copy_to, "video.txt")).unwrap(),
            "links and context\n"
        );
        assert!(std::path::Path::new(&alpha).exists(), "the original stays");
        assert!(
            std::path::Path::new(&resolve::py_path_join(&outdir, "video.txt")).exists(),
            "the description original stays"
        );
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains(&format!("copied - {copied_alpha}")),
            "{printed}"
        );
        assert!(
            printed.contains(&format!(
                "copied - {}",
                resolve::py_path_join(&copy_to, "video.txt")
            )),
            "{printed}"
        );
        assert!(
            !printed.contains("audio only for transcribing"),
            "{printed}"
        );
        assert_eq!(config::get(&s, "run_mode"), None, "settings untouched");
    }

    /// The `-s` mode with no subtitle file copies the placeholder
    /// alpha and the description, ends rc 1, and never asks.
    #[test]
    fn summary_list_no_text_copies_the_placeholder() {
        let mut world = InstallWorld::new("summary-copy-none", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        let copy_to = resolve::py_path_join(&world.dir, "ws-copy");
        let outdir2 = outdir.clone();
        let calls: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let mut rt = RunRt {
            spawn: Box::new(move |_binary: &str, args: &[String]| {
                seen.lock().unwrap().push(args.to_vec());
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--print") {
                    ("NA\n".to_string(), Vec::new(), 0)
                } else if has("--write-subs") {
                    std::fs::write(
                        resolve::py_path_join(&outdir2, "video.description"),
                        "links and context\n",
                    )
                    .unwrap();
                    (
                        String::new(),
                        b"ERROR: no subtitles for that video\n".to_vec(),
                        1,
                    )
                } else {
                    (String::new(), Vec::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr)),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let copy_to_for_call = copy_to.clone();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary_list(
                &s,
                &["https://x/y".to_string()],
                &copy_to_for_call,
                &mut ctx,
                &mut rt,
            )
        });
        assert_eq!(rc, 1);
        let copied_alpha = resolve::py_path_join(&copy_to, "video.en - alpha.txt");
        assert_eq!(
            std::fs::read_to_string(&copied_alpha).unwrap(),
            "no subtitles available\n"
        );
        assert_eq!(
            std::fs::read_to_string(resolve::py_path_join(&copy_to, "video.txt")).unwrap(),
            "links and context\n"
        );
        assert!(
            std::path::Path::new(&resolve::py_path_join(&outdir, "video.en - alpha.txt")).exists(),
            "the placeholder original stays in the downloads folder"
        );
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("summary - no text available (copied placeholder)"),
            "{printed}"
        );
        assert!(
            printed.contains(&format!("copied - {copied_alpha}")),
            "{printed}"
        );
        assert!(
            !printed.contains("audio only for transcribing"),
            "{printed}"
        );
        let calls = calls.lock().unwrap().clone();
        assert!(
            !calls.iter().any(|args| args.iter().any(|a| a == "-x")),
            "no audio pass in the non-interactive mode: {calls:?}"
        );
    }

    /// P32: an unwritable copy destination prints the could-not-copy
    /// line and never the copied-placeholder claim.
    #[test]
    fn summary_list_placeholder_claims_nothing_when_the_copy_fails() {
        let mut world = InstallWorld::new("summary-copy-fail", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        // a regular file where the copy folder's parent must be: the
        // folder can never be created under it
        let blocker = resolve::py_path_join(&world.dir, "blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let copy_to = resolve::py_path_join(&blocker, "copy");
        let outdir2 = outdir.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |_binary: &str, args: &[String]| {
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--print") {
                    ("NA\n".to_string(), Vec::new(), 0)
                } else if has("--write-subs") {
                    std::fs::write(
                        resolve::py_path_join(&outdir2, "video.description"),
                        "links and context\n",
                    )
                    .unwrap();
                    (
                        String::new(),
                        b"ERROR: no subtitles for that video\n".to_vec(),
                        1,
                    )
                } else {
                    (String::new(), Vec::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr)),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let copy_to_for_call = copy_to.clone();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary_list(
                &s,
                &["https://x/y".to_string()],
                &copy_to_for_call,
                &mut ctx,
                &mut rt,
            )
        });
        assert_eq!(rc, 1);
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains(&format!("summary - could not copy to {copy_to}")),
            "{printed}"
        );
        assert!(
            !printed.contains("(copied placeholder)"),
            "the claim waits for the copy: {printed}"
        );
    }

    /// P32: an accepted audio pass removes the placeholder alpha, so
    /// no stale "no subtitles available" sits beside the download.
    #[test]
    fn an_accepted_audio_pass_removes_the_placeholder() {
        let mut world = InstallWorld::new("summary-accept-clean", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        let media = resolve::py_path_join(&outdir, "video.mp3");
        let outdir2 = outdir.clone();
        let written = media.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |_binary: &str, args: &[String]| {
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if has("--print") {
                    ("NA\n".to_string(), Vec::new(), 0)
                } else if has("--write-subs") {
                    std::fs::write(
                        resolve::py_path_join(&outdir2, "video.description"),
                        "links and context\n",
                    )
                    .unwrap();
                    (
                        String::new(),
                        b"ERROR: no subtitles for that video\n".to_vec(),
                        1,
                    )
                } else {
                    std::fs::write(&written, b"audio").unwrap();
                    (String::new(), Vec::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr)),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        world.reader = ScriptedReader::new(vec![ScriptItem::Line("yes".to_string())]);
        let sink = world.sink();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary(&s, "https://x/y", &mut ctx, &mut rt)
        });
        assert_eq!(rc, 0);
        let placeholder = resolve::py_path_join(&outdir, "video.en - alpha.txt");
        assert!(
            !std::path::Path::new(&placeholder).exists(),
            "the accepted audio pass took the placeholder away"
        );
        let printed = lines.lock().unwrap().join("\n");
        assert!(printed.contains("summary - sound saved"), "{printed}");
    }

    /// The `-s` mode with subtitle files but no stripper copies the
    /// description only and ends rc 1 with the produced-no-text line.
    #[test]
    fn summary_list_without_a_stripper_copies_the_description_only() {
        let mut world = InstallWorld::new("summary-strip-miss-copy", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        let copy_to = resolve::py_path_join(&world.dir, "ws-copy");
        let sub = resolve::py_path_join(&outdir, "video.en.srt");
        let sub_for_yt = sub.clone();
        let outdir2 = outdir.clone();
        let mut rt = RunRt {
            spawn: Box::new(move |_binary: &str, args: &[String]| {
                if args.iter().any(|a| a == "--write-description") {
                    std::fs::write(
                        resolve::py_path_join(&outdir2, "video.description"),
                        "links and context\n",
                    )
                    .unwrap();
                }
                std::fs::write(&sub_for_yt, b"1\n").unwrap();
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(Vec::new())),
                    stderr: Box::new(std::io::Cursor::new(Vec::new())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(0)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let copy_to_for_call = copy_to.clone();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary_list(
                &s,
                &["https://x/y".to_string()],
                &copy_to_for_call,
                &mut ctx,
                &mut rt,
            )
        });
        assert_eq!(rc, 1);
        assert_eq!(
            std::fs::read_to_string(resolve::py_path_join(&copy_to, "video.txt")).unwrap(),
            "links and context\n"
        );
        assert!(
            !std::path::Path::new(&resolve::py_path_join(&copy_to, "video.en - alpha.txt"))
                .exists(),
            "no alpha copy without a stripper"
        );
        assert!(
            !std::path::Path::new(&resolve::py_path_join(&outdir, "video.en - alpha.txt")).exists(),
            "no placeholder either: subtitle files landed"
        );
        assert!(std::path::Path::new(&sub).exists(), "the subtitle stays");
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("summary - text stripper produced no text"),
            "{printed}"
        );
        assert!(!printed.contains("text saved"), "{printed}");
        assert!(!printed.contains("text stripper not found"), "{printed}");
    }

    /// The copy helper creates the folder, overwrites a destination,
    /// prints its line for the source itself, and reports a folder
    /// that cannot be created.
    #[test]
    fn copy_summary_files_creates_overwrites_and_skips_the_source_itself() {
        let mut world = InstallWorld::new("summary-copy-helper", "linux");
        let lines = Arc::clone(&world.lines);
        let src_dir = resolve::py_path_join(&world.dir, "src");
        std::fs::create_dir_all(&src_dir).unwrap();
        let source = resolve::py_path_join(&src_dir, "a.txt");
        std::fs::write(&source, b"new\n").unwrap();
        let made = resolve::py_path_join(&world.dir, "made");
        let blocker = resolve::py_path_join(&world.dir, "blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let sink = world.sink();
        with_ctx!(&mut world, sink, |ctx| {
            let src_dir = resolve::py_path_join(ctx.root, "src");
            let source = resolve::py_path_join(&src_dir, "a.txt");
            let made = resolve::py_path_join(ctx.root, "made");
            let blocker = resolve::py_path_join(ctx.root, "blocker");
            assert!(copy_summary_files(
                std::slice::from_ref(&source),
                &made,
                &mut ctx
            ));
            let dest = resolve::py_path_join(&made, "a.txt");
            assert_eq!(std::fs::read_to_string(&dest).unwrap(), "new\n");
            std::fs::write(&dest, b"old\n").unwrap();
            std::fs::write(&source, b"newer\n").unwrap();
            assert!(copy_summary_files(
                std::slice::from_ref(&source),
                &made,
                &mut ctx
            ));
            assert_eq!(std::fs::read_to_string(&dest).unwrap(), "newer\n");
            // the copy folder is the source folder: a line, no copy
            assert!(copy_summary_files(
                std::slice::from_ref(&source),
                &src_dir,
                &mut ctx
            ));
            assert_eq!(std::fs::read_to_string(&source).unwrap(), "newer\n");
            assert!(!copy_summary_files(&[source], &blocker, &mut ctx));
        });
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains(&format!(
                "copied - {}",
                resolve::py_path_join(&made, "a.txt")
            )),
            "{printed}"
        );
        assert!(
            printed.contains(&format!("summary - could not copy to {blocker}")),
            "{printed}"
        );
    }

    /// The `-s` list continues past a no-text url (rc 1 recorded) and
    /// the first nonzero rc is the final code.
    #[test]
    fn summary_list_continues_after_a_no_text_url() {
        let mut world = InstallWorld::new("summary-list-two", "linux");
        let outdir = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&outdir).unwrap();
        let host = resolve::host_platform();
        let yt = resolve::platform_bin_name(&host);
        std::fs::write(resolve::py_path_join(&world.bin_dir, yt), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "ffmpeg"), b"x").unwrap();
        std::fs::write(resolve::py_path_join(&world.bin_dir, "srtstripper"), b"x").unwrap();
        world.probe_answers.push_back(("2026.08.19".to_string(), 0));
        let lines = Arc::clone(&world.lines);
        let copy_to = resolve::py_path_join(&world.dir, "ws-copy");
        let outdir2 = outdir.clone();
        let calls: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let mut rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                seen.lock().unwrap().push(args.to_vec());
                let has = |needle: &str| args.iter().any(|a| a == needle);
                let (stdout, stderr, rc) = if binary.ends_with("srtstripper") {
                    let input = &args[0];
                    let alpha = format!(
                        "{} - alpha.txt",
                        input.strip_suffix(".srt").unwrap_or(input)
                    );
                    std::fs::write(&alpha, b"stripped\n").unwrap();
                    (
                        format!("PASS: mode=default, wrote 1 lines -> {alpha}\n"),
                        Vec::new(),
                        0,
                    )
                } else if has("--print") {
                    ("NA\n".to_string(), Vec::new(), 0)
                } else if has("--write-subs") && args.iter().any(|a| a == "https://x/one") {
                    std::fs::write(
                        resolve::py_path_join(&outdir2, "one.description"),
                        "one links\n",
                    )
                    .unwrap();
                    (
                        String::new(),
                        b"ERROR: no subtitles for that video\n".to_vec(),
                        1,
                    )
                } else if has("--write-subs") {
                    std::fs::write(resolve::py_path_join(&outdir2, "two.en.srt"), b"1\n").unwrap();
                    std::fs::write(
                        resolve::py_path_join(&outdir2, "two.description"),
                        "two links\n",
                    )
                    .unwrap();
                    (String::new(), Vec::new(), 0)
                } else {
                    (String::new(), Vec::new(), 0)
                };
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(stdout.into_bytes())),
                    stderr: Box::new(std::io::Cursor::new(stderr)),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let s = config::defaults();
        let sink = world.sink();
        let copy_to_for_call = copy_to.clone();
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_summary_list(
                &s,
                &["https://x/one".to_string(), "https://x/two".to_string()],
                &copy_to_for_call,
                &mut ctx,
                &mut rt,
            )
        });
        assert_eq!(rc, 1, "the first nonzero rc is the final code");
        assert_eq!(
            std::fs::read_to_string(resolve::py_path_join(&copy_to, "one.en - alpha.txt")).unwrap(),
            "no subtitles available\n"
        );
        assert_eq!(
            std::fs::read_to_string(resolve::py_path_join(&copy_to, "two.en - alpha.txt")).unwrap(),
            "stripped\n",
            "the second url ran after the first one's rc 1"
        );
        assert!(std::path::Path::new(&resolve::py_path_join(&copy_to, "one.txt")).exists());
        assert!(std::path::Path::new(&resolve::py_path_join(&copy_to, "two.txt")).exists());
        let printed = lines.lock().unwrap().join("\n");
        assert!(printed.contains("url 1 of 2"), "{printed}");
        assert!(printed.contains("url 2 of 2"), "{printed}");
        assert_eq!(config::get(&s, "run_mode"), None, "settings untouched");
        let calls = calls.lock().unwrap().clone();
        assert!(
            calls
                .iter()
                .any(|args| args.len() == 1 && args[0].ends_with("two.en.srt")),
            "the stripper ran for the second url: {calls:?}"
        );
    }

    /// A scripted converter run: every spawn is recorded, then the
    /// behavior writes (or does not write) the html; the child answers
    /// the given rc, which the mode ignores.
    fn mdconvert_rt<F>(rc: i64, mut behavior: F) -> (RunRt, SpawnCalls)
    where
        F: FnMut(&str, &[String]) + 'static,
    {
        let calls: SpawnCalls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let rt = RunRt {
            spawn: Box::new(move |binary: &str, args: &[String]| {
                seen.lock()
                    .unwrap()
                    .push((binary.to_string(), args.to_vec()));
                behavior(binary, args);
                Ok(Spawned {
                    stdout: Box::new(std::io::Cursor::new(Vec::new())),
                    stderr: Box::new(std::io::Cursor::new(Vec::new())),
                    child: Box::new(ScriptedHandle {
                        polls: vec![Some(rc)].into(),
                    }),
                })
            }),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        (rt, calls)
    }

    fn install_converter(world: &InstallWorld) -> String {
        let resources = resolve::py_path_join(&world.dir, "resources");
        std::fs::create_dir_all(&resources).unwrap();
        let exe = resolve::py_path_join(&resources, resolve::CONVERTER_EXE_NAME);
        std::fs::write(&exe, b"x").unwrap();
        exe
    }

    /// A2: a converted input reports its html; the converter's exit
    /// code (7 here) proves nothing, the fresh html is the proof.
    #[test]
    fn mdconvert_converts_and_reports_the_html() {
        let mut world = InstallWorld::new("mdconvert-ok", "linux");
        let converter = install_converter(&world);
        let work = resolve::py_path_join(&world.dir, "work");
        std::fs::create_dir_all(&work).unwrap();
        let input = resolve::py_path_join(&work, "a.md");
        std::fs::write(&input, b"# Title\n").unwrap();
        let html = resolve::py_path_join(&work, "a.html");
        std::fs::write(&html, b"old\n").unwrap();
        let lines = Arc::clone(&world.lines);
        let converter_seen = converter.clone();
        let input_seen = input.clone();
        let html_seen = html.clone();
        let (mut rt, calls) = mdconvert_rt(7, move |binary: &str, args: &[String]| {
            assert_eq!(binary, converter_seen);
            assert_eq!(args.len(), 2);
            assert_eq!(args[0], "--target");
            assert_eq!(args[1], input_seen);
            std::fs::write(&html_seen, b"fresh\n").unwrap();
        });
        let sink = world.sink();
        let inputs = vec![input.clone()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_mdconvert_list(&inputs, &mut ctx, &mut rt)
        });
        assert_eq!(rc, 0);
        assert_eq!(std::fs::read_to_string(&html).unwrap(), "fresh\n");
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains(&format!("converted - {html}")),
            "{printed}"
        );
        assert_eq!(calls.lock().unwrap().len(), 1);
    }

    /// A2: a stale html is deleted before the spawn, so a run that
    /// produces nothing cannot pass on the old file.
    #[test]
    fn mdconvert_deletes_a_stale_html_before_a_failed_run() {
        let mut world = InstallWorld::new("mdconvert-stale", "linux");
        install_converter(&world);
        let work = resolve::py_path_join(&world.dir, "work");
        std::fs::create_dir_all(&work).unwrap();
        let input = resolve::py_path_join(&work, "stale.md");
        std::fs::write(&input, b"# Title\n").unwrap();
        let html = resolve::py_path_join(&work, "stale.html");
        std::fs::write(&html, b"old\n").unwrap();
        let lines = Arc::clone(&world.lines);
        let (mut rt, calls) = mdconvert_rt(0, |_binary: &str, _args: &[String]| {});
        let sink = world.sink();
        let inputs = vec![input.clone()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_mdconvert_list(&inputs, &mut ctx, &mut rt)
        });
        assert_eq!(rc, 1);
        assert!(
            !std::path::Path::new(&html).exists(),
            "the stale html is gone"
        );
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains(&format!("mdconvert - no html produced for {input}")),
            "{printed}"
        );
        assert!(!printed.contains("converted -"), "{printed}");
        assert_eq!(calls.lock().unwrap().len(), 1);
    }

    /// P24: a directory named `<stem>.html` is never deleted before the
    /// spawn; the run answers the no-html failure line and the
    /// directory survives untouched.
    #[test]
    fn mdconvert_leaves_a_directory_named_html_untouched() {
        let mut world = InstallWorld::new("mdconvert-dirhtml", "linux");
        install_converter(&world);
        let work = resolve::py_path_join(&world.dir, "work");
        std::fs::create_dir_all(&work).unwrap();
        let input = resolve::py_path_join(&work, "dir.md");
        std::fs::write(&input, b"# Title\n").unwrap();
        let html = resolve::py_path_join(&work, "dir.html");
        std::fs::create_dir(&html).unwrap();
        let lines = Arc::clone(&world.lines);
        let (mut rt, _calls) = mdconvert_rt(0, |_binary: &str, _args: &[String]| {});
        let sink = world.sink();
        let inputs = vec![input.clone()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_mdconvert_list(&inputs, &mut ctx, &mut rt)
        });
        assert_eq!(rc, 1);
        assert!(
            std::path::Path::new(&html).is_dir(),
            "the directory survives"
        );
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains(&format!("mdconvert - no html produced for {input}")),
            "{printed}"
        );
        assert!(!printed.contains("converted -"), "{printed}");
    }

    /// P24: a converter that cannot start is named on the run's line,
    /// not only by the no-html verdict.
    #[test]
    fn mdconvert_reports_a_converter_that_cannot_start() {
        let mut world = InstallWorld::new("mdconvert-nostart", "linux");
        install_converter(&world);
        let work = resolve::py_path_join(&world.dir, "work");
        std::fs::create_dir_all(&work).unwrap();
        let input = resolve::py_path_join(&work, "nostart.md");
        std::fs::write(&input, b"# Title\n").unwrap();
        let lines = Arc::clone(&world.lines);
        let mut rt = RunRt {
            spawn: Box::new(
                |_binary: &str, _args: &[String]| -> std::io::Result<Spawned> {
                    Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no exe"))
                },
            ),
            watch: Box::new(|| {
                Box::new(ScriptedWatch {
                    hits: Vec::new().into(),
                })
            }),
            kill: Box::new(|_| {}),
            interrupted: Box::new(|| false),
            sleep_frame: Box::new(|| {}),
            interrupt_scope: None,
        };
        let sink = world.sink();
        let inputs = vec![input.clone()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_mdconvert_list(&inputs, &mut ctx, &mut rt)
        });
        assert_eq!(rc, 1);
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("mdconvert - could not start converter: no exe"),
            "{printed}"
        );
        assert!(
            printed.contains(&format!("mdconvert - no html produced for {input}")),
            "{printed}"
        );
    }

    /// A2: a missing file and a wrong extension are refused per input
    /// with no spawn; an uppercase .MD still converts.
    #[test]
    fn mdconvert_refuses_missing_and_wrong_extension_without_spawning() {
        let mut world = InstallWorld::new("mdconvert-refuse", "linux");
        install_converter(&world);
        let work = resolve::py_path_join(&world.dir, "work");
        std::fs::create_dir_all(&work).unwrap();
        let missing = resolve::py_path_join(&work, "missing.md");
        let pdf = resolve::py_path_join(&work, "notes.pdf");
        std::fs::write(&pdf, b"%PDF\n").unwrap();
        let upper = resolve::py_path_join(&work, "README.MD");
        std::fs::write(&upper, b"# Title\n").unwrap();
        let lines = Arc::clone(&world.lines);
        let (mut rt, calls) = mdconvert_rt(0, |_binary: &str, args: &[String]| {
            let html = std::path::Path::new(&args[1]).with_extension("html");
            std::fs::write(html, b"fresh\n").unwrap();
        });
        let sink = world.sink();
        let inputs = vec![missing.clone(), pdf.clone(), upper.clone()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_mdconvert_list(&inputs, &mut ctx, &mut rt)
        });
        assert_eq!(rc, 1, "the aggregate rc keeps the failures");
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains(&format!("mdconvert - not a markdown file: {missing}")),
            "{printed}"
        );
        assert!(
            printed.contains(&format!("mdconvert - not a markdown file: {pdf}")),
            "{printed}"
        );
        let upper_html = resolve::py_path_join(&work, "README.html");
        assert!(
            printed.contains(&format!("converted - {upper_html}")),
            "{printed}"
        );
        let calls = calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 1, "only the .MD input spawned: {calls:?}");
        assert_eq!(
            calls[0].1,
            vec!["--target".to_string(), upper.clone()],
            "the one spawn carries --target alone"
        );
    }

    /// A2: no converter anywhere is one whole-run line and rc 1.
    #[test]
    fn mdconvert_without_a_converter_is_one_whole_run_line() {
        let mut world = InstallWorld::new("mdconvert-none", "linux");
        let work = resolve::py_path_join(&world.dir, "work");
        std::fs::create_dir_all(&work).unwrap();
        let input = resolve::py_path_join(&work, "a.md");
        std::fs::write(&input, b"# Title\n").unwrap();
        let lines = Arc::clone(&world.lines);
        let (mut rt, _calls) = mdconvert_rt(0, |_binary: &str, _args: &[String]| {
            panic!("no spawn without a converter");
        });
        let sink = world.sink();
        let inputs = vec![input];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_mdconvert_list(&inputs, &mut ctx, &mut rt)
        });
        assert_eq!(rc, 1);
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("mdconvert - converter not found (resources/ beside ytsumrizer)"),
            "{printed}"
        );
        assert_eq!(
            printed
                .matches("mdconvert - converter not found (resources/ beside ytsumrizer)")
                .count(),
            1,
            "one whole-run line: {printed}"
        );
    }

    /// A2: a failure never stops the list; the aggregate rc stays 1.
    #[test]
    fn mdconvert_list_continues_after_a_failure() {
        let mut world = InstallWorld::new("mdconvert-list", "linux");
        install_converter(&world);
        let work = resolve::py_path_join(&world.dir, "work");
        std::fs::create_dir_all(&work).unwrap();
        let bad = resolve::py_path_join(&work, "bad.md");
        let good = resolve::py_path_join(&work, "good.md");
        std::fs::write(&bad, b"# Bad\n").unwrap();
        std::fs::write(&good, b"# Good\n").unwrap();
        let bad_html = resolve::py_path_join(&work, "bad.html");
        std::fs::write(&bad_html, b"old\n").unwrap();
        let lines = Arc::clone(&world.lines);
        let (mut rt, calls) = mdconvert_rt(0, |_binary: &str, args: &[String]| {
            if !args[1].ends_with("bad.md") {
                let html = std::path::Path::new(&args[1]).with_extension("html");
                std::fs::write(html, b"fresh\n").unwrap();
            }
        });
        let sink = world.sink();
        let inputs = vec![bad.clone(), good.clone()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_mdconvert_list(&inputs, &mut ctx, &mut rt)
        });
        assert_eq!(rc, 1);
        assert!(!std::path::Path::new(&bad_html).exists());
        let good_html = resolve::py_path_join(&work, "good.html");
        assert!(std::path::Path::new(&good_html).exists());
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains(&format!("mdconvert - no html produced for {bad}")),
            "{printed}"
        );
        assert!(
            printed.contains(&format!("converted - {good_html}")),
            "{printed}"
        );
        let calls = calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 2, "both inputs ran: {calls:?}");
        assert!(calls[0].1[1].ends_with("bad.md"), "{calls:?}");
        assert!(calls[1].1[1].ends_with("good.md"), "{calls:?}");
    }

    /// A3: the title parse shapes - alpha copy, markdown name, bare
    /// description name, an en-GB suffix, and a title whose dots and
    /// digits stay.
    #[test]
    fn convertok_title_parses_every_passed_shape() {
        assert_eq!(
            convertok_title("Some Video.en - alpha.txt").as_deref(),
            Some("Some Video")
        );
        assert_eq!(
            convertok_title("Some Video.en - alpha.md").as_deref(),
            Some("Some Video")
        );
        assert_eq!(
            convertok_title("Some Video.txt").as_deref(),
            Some("Some Video")
        );
        assert_eq!(
            convertok_title("Some Video.en-GB - alpha.txt").as_deref(),
            Some("Some Video")
        );
        assert_eq!(
            convertok_title("Some Video.en-GB.txt").as_deref(),
            Some("Some Video")
        );
        assert_eq!(
            convertok_title("My.Video.2.en - alpha.txt").as_deref(),
            Some("My.Video.2")
        );
        assert_eq!(
            convertok_title("My.Video.2.txt").as_deref(),
            Some("My.Video.2")
        );
        assert_eq!(convertok_title("plainname"), None);
        assert_eq!(convertok_title("Video.en"), None);
        assert_eq!(convertok_title(" - alpha.txt"), None);
    }

    /// P26: an empty title after the alpha strip deletes nothing and
    /// answers the nothing-to-delete line naming the argument.
    #[test]
    fn convertok_rejects_the_empty_title() {
        let mut world = InstallWorld::new("convertok-empty", "linux");
        let downloads = resolve::py_path_join(&world.dir, "custom-dl");
        std::fs::create_dir_all(&downloads).unwrap();
        for name in [".txt", ".description", ".en - alpha.txt", ".en.srt"] {
            std::fs::write(resolve::py_path_join(&downloads, name), b"x").unwrap();
        }
        let lines = Arc::clone(&world.lines);
        let mut s = config::defaults();
        config::set(&mut s, "output_dir", Value::Str(downloads.clone()));
        let sink = world.sink();
        let inputs = vec![" - alpha.txt".to_string()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_convertok_list(&inputs, &s, &mut ctx)
        });
        assert_eq!(rc, 1);
        for name in [".txt", ".description", ".en - alpha.txt", ".en.srt"] {
            let kept = resolve::py_path_join(&downloads, name);
            assert!(std::path::Path::new(&kept).exists(), "survives: {name}");
        }
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("convertok - nothing to delete for  - alpha.txt"),
            "{printed}"
        );
    }

    /// P34: the delete set ignores extension case, so another tool's
    /// uppercase subtitle and description files match like lowercase.
    #[test]
    fn convertok_name_matches_ignores_extension_case() {
        assert!(convertok_name_matches("Some Video.EN.SRT", "Some Video"));
        assert!(convertok_name_matches(
            "Some Video.DESCRIPTION",
            "Some Video"
        ));
        assert!(convertok_name_matches("Some Video.TXT", "Some Video"));
        assert!(convertok_name_matches(
            "Some Video.en - alpha.TXT",
            "Some Video"
        ));
        assert!(!convertok_name_matches("Some Video.MP4", "Some Video"));
        assert!(!convertok_name_matches("Some Video 2.EN.SRT", "Some Video"));
    }

    /// A3: the enumerated delete set goes, a media file and a
    /// same-prefix other video survive, and the passed workspace
    /// file itself is untouched (the hard boundary).
    #[test]
    fn convertok_deletes_only_the_enumerated_downloads_set() {
        let mut world = InstallWorld::new("convertok-set", "linux");
        let downloads = resolve::py_path_join(&world.dir, "custom-dl");
        std::fs::create_dir_all(&downloads).unwrap();
        for name in [
            "Some Video.txt",
            "Some Video.description",
            "Some Video.en - alpha.txt",
            "Some Video.en.srt",
            "Some Video.en.vtt",
            "Some Video.en-GB.ass",
            "Some Video.mp4",
            "Some Video 2.en.srt",
            "Some Video 2.txt",
            "Other.en.srt",
        ] {
            std::fs::write(resolve::py_path_join(&downloads, name), b"x").unwrap();
        }
        let workspace = resolve::py_path_join(&world.dir, "workspace");
        std::fs::create_dir_all(&workspace).unwrap();
        let passed = resolve::py_path_join(&workspace, "Some Video.en - alpha.txt");
        std::fs::write(&passed, b"workspace copy\n").unwrap();
        let lines = Arc::clone(&world.lines);
        let mut s = config::defaults();
        config::set(&mut s, "output_dir", Value::Str(downloads.clone()));
        let sink = world.sink();
        let inputs = vec![passed.clone()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_convertok_list(&inputs, &s, &mut ctx)
        });
        assert_eq!(rc, 0);
        for name in [
            "Some Video.txt",
            "Some Video.description",
            "Some Video.en - alpha.txt",
            "Some Video.en.srt",
            "Some Video.en.vtt",
            "Some Video.en-GB.ass",
        ] {
            let gone = resolve::py_path_join(&downloads, name);
            assert!(!std::path::Path::new(&gone).exists(), "deleted: {name}");
        }
        for name in [
            "Some Video.mp4",
            "Some Video 2.en.srt",
            "Some Video 2.txt",
            "Other.en.srt",
        ] {
            let kept = resolve::py_path_join(&downloads, name);
            assert!(std::path::Path::new(&kept).exists(), "survives: {name}");
        }
        assert_eq!(
            std::fs::read_to_string(&passed).unwrap(),
            "workspace copy\n",
            "the passed workspace file itself is never deleted"
        );
        let printed = lines.lock().unwrap().join("\n");
        for name in [
            "Some Video.txt",
            "Some Video.description",
            "Some Video.en - alpha.txt",
            "Some Video.en.srt",
            "Some Video.en.vtt",
            "Some Video.en-GB.ass",
        ] {
            assert!(
                printed.contains(&format!(
                    "deleted - {}",
                    resolve::py_path_join(&downloads, name)
                )),
                "reported deleted: {name}: {printed}"
            );
        }
        assert!(
            !printed.contains(&format!("deleted - {passed}")),
            "no delete line for the workspace file: {printed}"
        );
    }

    /// A3: an argument that matches nothing is one failure line and
    /// rc 1, and the folder's other files stay.
    #[test]
    fn convertok_reports_a_no_match_argument() {
        let mut world = InstallWorld::new("convertok-none", "linux");
        let downloads = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&downloads).unwrap();
        let unrelated = resolve::py_path_join(&downloads, "Other.en.srt");
        std::fs::write(&unrelated, b"x").unwrap();
        let lines = Arc::clone(&world.lines);
        let mut s = config::defaults();
        config::set(&mut s, "output_dir", Value::Str(downloads.clone()));
        let sink = world.sink();
        let inputs = vec!["Nope.en - alpha.txt".to_string()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_convertok_list(&inputs, &s, &mut ctx)
        });
        assert_eq!(rc, 1);
        assert!(std::path::Path::new(&unrelated).exists());
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("convertok - nothing to delete for Nope"),
            "{printed}"
        );
    }

    /// A3: a missing downloads folder is the same no-match report.
    #[test]
    fn convertok_reports_a_missing_downloads_folder() {
        let mut world = InstallWorld::new("convertok-nofolder", "linux");
        let downloads = resolve::py_path_join(&world.dir, "gone-dl");
        let lines = Arc::clone(&world.lines);
        let mut s = config::defaults();
        config::set(&mut s, "output_dir", Value::Str(downloads));
        let sink = world.sink();
        let inputs = vec!["Nope.en - alpha.md".to_string()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_convertok_list(&inputs, &s, &mut ctx)
        });
        assert_eq!(rc, 1);
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("convertok - nothing to delete for Nope"),
            "{printed}"
        );
    }

    /// A3: a directory named like a subtitle file is never a regular
    /// file, so it is skipped and reported as nothing to delete.
    #[test]
    fn convertok_skips_a_directory_named_like_a_subtitle() {
        let mut world = InstallWorld::new("convertok-dir", "linux");
        let downloads = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(resolve::py_path_join(&downloads, "Video.en.srt")).unwrap();
        let lines = Arc::clone(&world.lines);
        let mut s = config::defaults();
        config::set(&mut s, "output_dir", Value::Str(downloads.clone()));
        let sink = world.sink();
        let inputs = vec!["Video.en - alpha.txt".to_string()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_convertok_list(&inputs, &s, &mut ctx)
        });
        assert_eq!(rc, 1);
        assert!(
            std::path::Path::new(&resolve::py_path_join(&downloads, "Video.en.srt")).is_dir(),
            "the directory stays"
        );
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("convertok - nothing to delete for Video"),
            "{printed}"
        );
        assert!(!printed.contains("deleted -"), "{printed}");
    }

    /// A3: a file matched by two arguments is deleted and reported
    /// once, and the duplicate argument is no failure.
    #[test]
    fn convertok_reports_a_file_matched_twice_once() {
        let mut world = InstallWorld::new("convertok-twice", "linux");
        let downloads = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&downloads).unwrap();
        for name in ["Clip.txt", "Clip.en-GB - alpha.txt", "Clip.en-GB.vtt"] {
            std::fs::write(resolve::py_path_join(&downloads, name), b"x").unwrap();
        }
        let lines = Arc::clone(&world.lines);
        let mut s = config::defaults();
        config::set(&mut s, "output_dir", Value::Str(downloads.clone()));
        let sink = world.sink();
        let inputs = vec!["Clip.en-GB - alpha.md".to_string(), "Clip.txt".to_string()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_convertok_list(&inputs, &s, &mut ctx)
        });
        assert_eq!(rc, 0, "the second argument re-matches the same set");
        for name in ["Clip.txt", "Clip.en-GB - alpha.txt", "Clip.en-GB.vtt"] {
            assert!(
                !std::path::Path::new(&resolve::py_path_join(&downloads, name)).exists(),
                "deleted: {name}"
            );
        }
        let printed = lines.lock().unwrap().join("\n");
        for name in ["Clip.txt", "Clip.en-GB - alpha.txt", "Clip.en-GB.vtt"] {
            let line = format!("deleted - {}", resolve::py_path_join(&downloads, name));
            assert_eq!(printed.matches(&line).count(), 1, "once: {line}: {printed}");
        }
        assert!(!printed.contains("nothing to delete"), "{printed}");
    }

    /// A3: a name with no droppable extension deletes nothing; the
    /// downloads file that shares its stem survives.
    #[test]
    fn convertok_refuses_a_name_with_no_extension() {
        let mut world = InstallWorld::new("convertok-noext", "linux");
        let downloads = resolve::py_path_join(&world.dir, resolve::DOWNLOADS_DIR_NAME);
        std::fs::create_dir_all(&downloads).unwrap();
        let kept = resolve::py_path_join(&downloads, "Video.txt");
        std::fs::write(&kept, b"x").unwrap();
        let lines = Arc::clone(&world.lines);
        let mut s = config::defaults();
        config::set(&mut s, "output_dir", Value::Str(downloads));
        let sink = world.sink();
        let inputs = vec!["Video".to_string(), "Video.pdf".to_string()];
        let rc = with_ctx!(&mut world, sink, |ctx| {
            do_convertok_list(&inputs, &s, &mut ctx)
        });
        assert_eq!(rc, 1);
        assert!(std::path::Path::new(&kept).exists(), "nothing was deleted");
        let printed = lines.lock().unwrap().join("\n");
        assert!(
            printed.contains("convertok - nothing to delete for Video"),
            "{printed}"
        );
        assert!(
            printed.contains("convertok - nothing to delete for Video.pdf"),
            "{printed}"
        );
        assert!(!printed.contains("deleted -"), "{printed}");
    }

    /// The summary prompt accepts y/yes/on/1 and skips on n/no/off/0,
    /// an empty line and anything else.
    #[test]
    fn summary_prompt_answers_match_the_contract() {
        for text in ["y", "Y", "yes", "YES", " yes ", "on", "1"] {
            assert!(summary_wants_audio(text), "text {text:?}");
        }
        for text in ["n", "N", "no", "NO", "off", "0", "", "maybe", "yy"] {
            assert!(!summary_wants_audio(text), "text {text:?}");
        }
    }
}
