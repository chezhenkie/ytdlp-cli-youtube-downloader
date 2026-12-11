//! Scripted yt-dlp stand-in for the offline differential and session
//! tests (phase 7 evidence: fake yt-dlp binaries in
//! the harness and session trees, never the network). Development tool
//! only: it is never part of a release bundle and nothing in `cli/`
//! depends on it.
//!
//! Scripting is entirely environment-driven, so one scenario needs no
//! respawn logic:
//!
//!   FAKE_YTDLP_MODE   ok (default) | fail | probe-fail | sleep | slow
//!                     | sub-ok | sub-miss | sub-429 | update-fail
//!   FAKE_YTDLP_SUB_MODE  the mode for a `--skip-download` invocation,
//!                     default sub-ok
//!   FAKE_YTDLP_ARGV   file to append the invocation record to: one
//!                     `mode=...` line, one line per argv element, one
//!                     blank line per invocation
//!   FAKE_YTDLP_PID_FILE  file to write this process's pid to (the
//!                     100-run test checks no process lingers)
//!   FAKE_YTDLP_NAME   the produced file name, default video.mp4
//!   FAKE_YTDLP_SIZE   bytes written for the final file, default 32768
//!   FAKE_YTDLP_SLEEP  seconds `sleep` mode stays alive, default 60
//!   FAKE_YTDLP_VERSION  the version `--version` answers after a `-U`,
//!                     default 2026.10.01
//!   FAKE_YTDLP_UPDATED  marker file a `-U` writes and `--version` reads,
//!                     so one process does not inherit another's update
//!
//! It answers `--version`/`-version` like yt-dlp (rc 0, the pinned
//! string), reads `-P home:` out of its own argv exactly like the real
//! yt-dlp would, keeps intermediates in `<outdir>/.ytsumrizer-tmp`, and its
//! stdout shapes are the ones the wrapper scrapes ([download] lines,
//! `Writing video subtitles to:`). `-U` is the self-update the updaters
//! run: it prints yt-dlp's own wording, answers rc 0, and from then on
//! `--version` reports the newer version - so a whole update round can
//! be played offline (`update-fail` is the rc-nonzero variant). `fail`
//! and `sub-429` write stderr lines in yt-dlp's wording; everything is
//! deterministic, ASCII and flushed per line.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

const VERSION_LINE: &str = "2026.08.19";
const DEFAULT_NAME: &str = "video.mp4";
const DEFAULT_SIZE: u64 = 32768;
const DEFAULT_SLEEP_SECS: u64 = 60;
const SRT_FIXTURE: &str =
    "1\n00:00:00,000 --> 00:00:01,000\nalpha\n\n2\n00:00:01,000 --> 00:00:02,000\nbeta\n";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mode = env::var("FAKE_YTDLP_MODE").unwrap_or_else(|_| "ok".to_string());
    if let Ok(path) = env::var("FAKE_YTDLP_PID_FILE") {
        let _ = fs::write(path, std::process::id().to_string());
    }
    record_argv(&mode, &args);

    // `-U` is yt-dlp's own self-update; the stand-in cannot fetch, so it
    // reports the version it is running and flips its own version line
    // for the probe that follows. The wording is yt-dlp's.
    if args.len() == 1 && args[0] == "-U" {
        println!("Latest version: {}", updated_version());
        flush_stdout();
        if mode == "update-fail" {
            eprintln!("ERROR: unable to download the latest release");
            return ExitCode::from(1);
        }
        // a real -U replaces the binary in place, so the mtime the
        // wrapper's probe memo keys on changes; the stand-in does the
        // same (rename over the running image is legal, writing into it
        // is not), so the post-update probe is a real spawn and not a
        // cache hit. A failed copy or rename is this run's failure: no
        // up-to-date wording follows it.
        match env::current_exe() {
            Ok(exe) => {
                let staged = exe.with_extension("self-update");
                if let Err(e) = fs::copy(&exe, &staged) {
                    eprintln!("ERROR: unable to stage the self-update: {e}");
                    return ExitCode::from(1);
                }
                if let Err(e) = fs::rename(&staged, &exe) {
                    let _ = fs::remove_file(&staged);
                    eprintln!("ERROR: unable to replace the binary: {e}");
                    return ExitCode::from(1);
                }
            }
            Err(e) => {
                eprintln!("ERROR: unable to resolve the running binary: {e}");
                return ExitCode::from(1);
            }
        }
        if let Ok(path) = env::var("FAKE_YTDLP_UPDATED") {
            let _ = fs::write(&path, updated_version());
        }
        println!(
            "yt-dlp is up to date ({VERSION_LINE} -> {})",
            updated_version()
        );
        flush_stdout();
        return ExitCode::SUCCESS;
    }

    // the preflight probe answers before any mode logic
    if args.len() == 1 && (args[0] == "--version" || args[0] == "-version") {
        if mode == "probe-fail" {
            eprintln!("fake probe banner: this build will not answer");
            return ExitCode::from(1);
        }
        println!(
            "{}",
            if updated() {
                updated_version()
            } else {
                VERSION_LINE.to_string()
            }
        );
        return ExitCode::SUCCESS;
    }

    let outdir = outdir_from_args(&args).unwrap_or_else(|| PathBuf::from("."));
    let name = env::var("FAKE_YTDLP_NAME").unwrap_or_else(|_| DEFAULT_NAME.to_string());
    let size = env::var("FAKE_YTDLP_SIZE")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(DEFAULT_SIZE);
    let tmp = outdir.join(".ytsumrizer-tmp");
    let base = Path::new(&name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.clone());

    // --write-description: the info field lands beside the media, exactly
    // where yt-dlp writes it; the wrapper renames it to .txt
    if args.iter().any(|a| a == "--write-description") {
        let _ = fs::create_dir_all(&outdir);
        let _ = fs::write(
            outdir.join(format!("{base}.description")),
            "fake description\nhttps://example.invalid/links\n",
        );
    }

    // the wrapper runs yt-dlp twice (video pass, then a subtitle pass
    // with --skip-download); the sub mode script is separate
    let sub_mode = env::var("FAKE_YTDLP_SUB_MODE").unwrap_or_else(|_| "sub-ok".to_string());
    let effective = if args.iter().any(|a| a == "--skip-download") {
        sub_mode
    } else {
        mode
    };

    match effective.as_str() {
        "sleep" => {
            write_file(&tmp.join(format!("{name}.part")), 4096);
            write_file(&tmp.join(format!("{name}.ytdl")), 64);
            println!("[download]  12.3% of 1.50MiB at 2.34MiB/s ETA 00:12");
            flush_stdout();
            let secs = env::var("FAKE_YTDLP_SLEEP")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(DEFAULT_SLEEP_SECS);
            thread::sleep(Duration::from_secs(secs));
            ExitCode::SUCCESS
        }
        "fail" => {
            println!("[download] Destination: {}", outdir.join(&name).display());
            println!("[download]   5.0% of 1.50MiB at 2.34MiB/s ETA 00:12");
            flush_stdout();
            eprintln!("WARNING: fake warning line");
            eprintln!("ERROR: unable to rename file: [WinError 32] fake holder");
            write_file(&tmp.join(format!("{name}.part")), 2048);
            ExitCode::from(3)
        }
        "slow" => {
            println!("[download] Destination: {}", outdir.join(&name).display());
            flush_stdout();
            for pct in ["  10.0%", "  40.0%", "  70.0%", " 100.0%"] {
                thread::sleep(Duration::from_millis(200));
                println!("[download] {pct} of 1.50MiB at 2.34MiB/s ETA 00:12");
                flush_stdout();
            }
            write_file(&outdir.join(&name), size);
            ExitCode::SUCCESS
        }
        "sub-ok" => {
            for code in ["en", "en-GB"] {
                let sub = outdir.join(format!("{base}.{code}.vtt"));
                println!("Writing video subtitles to: {}", sub.display());
                flush_stdout();
                let _ = fs::create_dir_all(&outdir);
                let _ = fs::write(outdir.join(format!("{base}.{code}.srt")), SRT_FIXTURE);
            }
            ExitCode::SUCCESS
        }
        "sub-miss" => ExitCode::SUCCESS,
        "sub-429" => {
            eprintln!(
                "ERROR: Unable to download video subtitles for 'en': \
                 HTTP Error 429: Too Many Requests"
            );
            write_file(&tmp.join(format!("{base}.en.vtt")), 128);
            ExitCode::from(1)
        }
        _ => {
            // "ok": the polite path that leaves a finished file behind
            println!("[download] Destination: {}", outdir.join(&name).display());
            println!("[download]   5.0% of 1.50MiB at 2.34MiB/s ETA 00:12");
            println!("[download] 100% of 1.50MiB in 00:01");
            flush_stdout();
            write_file(&outdir.join(&name), size);
            ExitCode::SUCCESS
        }
    }
}

/// Whether a `-U` already ran in this stand-in's lifetime, and the
/// version the probe answers afterwards.
fn updated_version() -> String {
    env::var("FAKE_YTDLP_VERSION").unwrap_or_else(|_| "2026.10.01".to_string())
}

/// The update marker is a file beside the invocation record: a fresh
/// process must not inherit the newer version from a previous round.
fn updated() -> bool {
    match env::var("FAKE_YTDLP_UPDATED") {
        Ok(path) => Path::new(&path).exists(),
        Err(_) => false,
    }
}

/// `-P home:<dir>` out of the argv, exactly how the wrapper hands the
/// output folder over to yt-dlp.
fn outdir_from_args(args: &[String]) -> Option<PathBuf> {
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "-P"
            && let Some(value) = it.next()
            && let Some(rest) = value.strip_prefix("home:")
        {
            return Some(PathBuf::from(rest));
        }
    }
    None
}

fn flush_stdout() {
    let _ = std::io::stdout().flush();
}

/// Escape one record field so a newline-bearing argument stays on the
/// single line the record format promises: backslash first, then the
/// line breaks it would otherwise split across.
fn escape_record_field(field: &str) -> String {
    field
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

/// Append the invocation record when FAKE_YTDLP_ARGV is set.
fn record_argv(mode: &str, args: &[String]) {
    let Ok(path) = env::var("FAKE_YTDLP_ARGV") else {
        return;
    };
    let Ok(file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let mut w = BufWriter::new(file);
    let _ = writeln!(w, "mode={}", escape_record_field(mode));
    for arg in args {
        let _ = writeln!(w, "{}", escape_record_field(arg));
    }
    let _ = writeln!(w);
    let _ = w.flush();
}

/// Write `size` zero bytes to `path`, creating parent directories.
fn write_file(path: &Path, size: u64) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(file) = fs::File::create(path) {
        let mut w = BufWriter::new(file);
        let mut left = size;
        let chunk = vec![0u8; 65536];
        while left > 0 {
            let take = left.min(chunk.len() as u64) as usize;
            if w.write_all(&chunk[..take]).is_err() {
                return;
            }
            left -= take as u64;
        }
        let _ = w.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::escape_record_field;

    #[test]
    fn record_fields_escape_newlines_and_backslashes() {
        assert_eq!(escape_record_field("a\nb\rc\\d"), "a\\nb\\rc\\\\d");
        assert_eq!(escape_record_field("plain"), "plain");
    }
}
