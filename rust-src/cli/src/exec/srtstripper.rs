//! The srt timecode stripper (FR-20): after a successful subtitle pass
//! the standalone srtstripper binary runs over every subtitle file the
//! pass wrote, and the stripped copy lands next to the subtitle (the
//! tool's own output naming). The binary ships in `bin/` or lives on
//! PATH; a missing binary or a failing run is a report line, never a
//! download failure. The spawn goes through the same `RunRt.spawn` seam
//! as yt-dlp, so tests script whole passes offline.

use super::run::Spawned;
use crate::resolve;
use std::io::BufRead;

/// The srtstripper flag for a menu mode name. The text mode takes no
/// flag; an unknown mode string falls back to it. Stored settings values
/// are canonicalized by `config::srt_mode` before they reach this map.
pub fn mode_flag(mode: &str) -> Option<&'static str> {
    match mode {
        "text" => None,
        "timecode" => Some("--timecode"),
        "numbered" => Some("--numbered"),
        _ => None,
    }
}

fn is_sub_name(name: &str) -> bool {
    let lower = if cfg!(windows) {
        name.to_lowercase()
    } else {
        name.to_string()
    };
    lower.ends_with(".srt")
        || lower.ends_with(".vtt")
        || lower.ends_with(".ass")
        || lower.ends_with(".ssa")
}

/// Subtitle files with their mtimes, taken before a pass so the files
/// that pass wrote can be told apart from an earlier list item's.
pub struct SubSnapshot(Vec<(String, f64)>);

pub fn subs_snapshot(folder: &str) -> SubSnapshot {
    SubSnapshot(sub_files(folder))
}

/// The subtitle files that appeared or changed since `before`. A list
/// item can start seconds after the previous item wrote its own file,
/// so an mtime window alone would count that file as this pass's work.
/// Read order, not mtime order: the report lists them as the directory
/// yields them.
pub fn subs_written(folder: &str, before: &SubSnapshot) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (path, mtime) in sub_files(folder) {
        let fresh = match before.0.iter().find(|(seen, _)| seen == &path) {
            Some((_, old)) => mtime > *old,
            None => true,
        };
        if fresh {
            found.push(path);
        }
    }
    found
}

/// The subtitle files `folder` holds with their mtimes.
fn sub_files(folder: &str) -> Vec<(String, f64)> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let mut found: Vec<(String, f64)> = Vec::new();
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
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_sub_name(&name) {
            continue;
        }
        let Some(mtime) = resolve::mtime_from_meta(&meta) else {
            continue;
        };
        found.push((resolve::path_render(&path.to_string_lossy()), mtime));
    }
    found
}

/// The stripped output path out of the tool's report: the tail of the
/// last `PASS: ... -> <path>` line, empty when the tool said nothing.
fn pass_line_path(stdout: &str) -> String {
    stdout
        .lines()
        .rev()
        .find(|l| l.starts_with("PASS:"))
        .and_then(|line| line.rsplit_once(" -> "))
        .map(|(_, path)| path.trim().to_string())
        .unwrap_or_default()
}

fn read_all(reader: &mut (dyn BufRead + Send)) -> String {
    super::run::read_all_capped(reader, super::run::MAX_HELPER_OUTPUT)
}

/// The strip deadline (P02): far above every legitimate strip, and a
/// timeout takes the visible no-text path instead of hanging the run.
const RUN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(600);

/// One srtstripper run over one file through the spawn seam. Ok carries
/// the output path from the tool's PASS line; a zero exit without a PASS
/// line is an error, because the run produced no proof of a written file.
/// Err carries "srtstripper failed (rc=N): <first output line>". The
/// caller counts the path only when it names an existing regular file
/// (`strip_files`, P04); this seam only parses the verdict.
pub fn run_one(
    binary: &str,
    input: &str,
    mode: &str,
    spawn: &mut dyn FnMut(&str, &[String]) -> std::io::Result<Spawned>,
) -> Result<String, String> {
    let mut kill = super::run::kill_tree_real;
    run_one_with(
        binary,
        input,
        mode,
        spawn,
        RUN_TIMEOUT,
        &super::run::interrupt_pending,
        &mut kill,
    )
}

/// `run_one` with the wait injected: the deadline, the interrupt
/// predicate and the tree kill are the caller's, so tests shorten the
/// deadline instead of waiting out the production one.
pub fn run_one_with(
    binary: &str,
    input: &str,
    mode: &str,
    spawn: &mut dyn FnMut(&str, &[String]) -> std::io::Result<Spawned>,
    timeout: std::time::Duration,
    interrupted: &dyn Fn() -> bool,
    kill: &mut dyn FnMut(&mut dyn super::run::ChildHandle),
) -> Result<String, String> {
    let mut args: Vec<String> = vec![input.to_string()];
    if let Some(flag) = mode_flag(mode) {
        args.push(flag.to_string());
    }
    let spawned = match spawn(binary, &args) {
        Ok(spawned) => spawned,
        Err(e) => return Err(format!("srtstripper failed: could not start: {e}")),
    };
    let Spawned {
        mut stdout,
        mut stderr,
        mut child,
    } = spawned;
    // both pipes are drained concurrently while the child is polled to
    // its deadline: a child that fills the 64 KiB stderr pipe while
    // stdout is still being read would block forever in a sequential
    // drain and freeze the menu (the download run's two pump threads
    // do the same)
    let stderr_text = std::thread::spawn(move || read_all(stderr.as_mut()));
    let stdout_text = std::thread::spawn(move || read_all(stdout.as_mut()));
    let outcome = super::run::wait_bounded(&mut *child, timeout, interrupted, kill);
    let stdout = stdout_text.join().unwrap_or_default();
    let stderr = stderr_text.join().unwrap_or_default();
    let rc = match outcome {
        super::run::BoundedWait::Rc(rc) => rc,
        super::run::BoundedWait::TimedOut => {
            return Err(format!("srtstripper failed: timed out after {timeout:?}"));
        }
        super::run::BoundedWait::Interrupted => {
            return Err("srtstripper failed: interrupted".to_string());
        }
    };
    if rc != 0 {
        let first = stderr
            .lines()
            .chain(stdout.lines())
            .map(|l| l.trim())
            .find(|l| !l.is_empty())
            .unwrap_or("no output");
        return Err(format!("srtstripper failed (rc={rc}): {first}"));
    }
    let path = pass_line_path(&stdout);
    if path.is_empty() {
        return Err("srtstripper failed: no PASS line".to_string());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct OkChild(i64);

    impl super::super::run::ChildHandle for OkChild {
        fn poll(&mut self) -> Option<i64> {
            Some(self.0)
        }
        fn wait(&mut self) -> i64 {
            self.0
        }
        fn pid(&self) -> u32 {
            7
        }
    }

    fn scripted_spawn(
        stdout: &'static str,
        stderr: &'static str,
        rc: i64,
    ) -> impl FnMut(&str, &[String]) -> std::io::Result<Spawned> {
        move |binary: &str, _args: &[String]| {
            assert_eq!(binary, "srtstripper");
            Ok(Spawned {
                stdout: Box::new(std::io::Cursor::new(stdout.as_bytes().to_vec())),
                stderr: Box::new(std::io::Cursor::new(stderr.as_bytes().to_vec())),
                child: Box::new(OkChild(rc)),
            })
        }
    }

    #[test]
    fn mode_flag_maps_the_menu_modes() {
        assert_eq!(mode_flag("text"), None);
        assert_eq!(mode_flag("timecode"), Some("--timecode"));
        assert_eq!(mode_flag("numbered"), Some("--numbered"));
        assert_eq!(
            mode_flag("junk"),
            None,
            "unknown mode falls back to the text mode"
        );
    }

    #[test]
    fn run_one_reads_the_pass_line() {
        let mut spawn = scripted_spawn(
            "PASS: mode=default, wrote 5 lines from 9 input lines -> /out/video.en - alpha.txt\n",
            "",
            0,
        );
        let got = run_one("srtstripper", "/in/video.en.srt", "text", &mut spawn).unwrap();
        assert_eq!(got, "/out/video.en - alpha.txt");
    }

    #[test]
    fn run_one_passes_the_mode_flag() {
        let seen = std::rc::Rc::<std::cell::RefCell<Vec<Vec<String>>>>::default();
        let seen2 = std::rc::Rc::clone(&seen);
        let mut spawn = move |_binary: &str, args: &[String]| -> std::io::Result<Spawned> {
            seen2.borrow_mut().push(args.to_vec());
            Ok(Spawned {
                stdout: Box::new(std::io::Cursor::new(b"PASS: x -> out.txt\n".to_vec())),
                stderr: Box::new(std::io::Cursor::new(Vec::new())),
                child: Box::new(OkChild(0)),
            })
        };
        assert_eq!(
            run_one("srtstripper", "x.srt", "timecode", &mut spawn).unwrap(),
            "out.txt"
        );
        let want: Vec<Vec<String>> = vec![vec!["x.srt".to_string(), "--timecode".to_string()]];
        assert_eq!(*seen.borrow(), want);
        assert_eq!(
            run_one("srtstripper", "x.srt", "text", &mut spawn).unwrap(),
            "out.txt"
        );
        assert_eq!(seen.borrow().last().unwrap(), &vec!["x.srt".to_string()]);
    }

    #[test]
    fn run_one_rejects_a_silent_success() {
        let mut spawn = scripted_spawn("", "", 0);
        let got = run_one("srtstripper", "x.srt", "text", &mut spawn);
        assert_eq!(got, Err("srtstripper failed: no PASS line".to_string()));
    }

    #[test]
    fn run_one_reports_the_failure() {
        let mut spawn = scripted_spawn("", "FAIL: input not found: x.srt\n", 2);
        let got = run_one("srtstripper", "x.srt", "text", &mut spawn);
        assert_eq!(
            got,
            Err("srtstripper failed (rc=2): FAIL: input not found: x.srt".to_string())
        );
    }

    #[test]
    fn run_one_reports_a_start_failure() {
        let mut spawn = |_binary: &str, _args: &[String]| -> std::io::Result<Spawned> {
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no exe"))
        };
        let got = run_one("srtstripper", "x.srt", "text", &mut spawn);
        assert!(
            got.unwrap_err()
                .starts_with("srtstripper failed: could not start")
        );
    }

    /// A child that never exits until the kill flag lands (P02).
    struct SleepChild(std::sync::Arc<std::sync::atomic::AtomicBool>);

    impl super::super::run::ChildHandle for SleepChild {
        fn poll(&mut self) -> Option<i64> {
            if self.0.load(std::sync::atomic::Ordering::SeqCst) {
                Some(-9)
            } else {
                None
            }
        }
        fn wait(&mut self) -> i64 {
            -9
        }
        fn pid(&self) -> u32 {
            7
        }
    }

    fn sleeping_spawn(
        killed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> impl FnMut(&str, &[String]) -> std::io::Result<Spawned> {
        move |_binary: &str, _args: &[String]| {
            Ok(Spawned {
                stdout: Box::new(std::io::Cursor::new(Vec::new())),
                stderr: Box::new(std::io::Cursor::new(Vec::new())),
                child: Box::new(SleepChild(killed.clone())),
            })
        }
    }

    #[test]
    fn a_child_past_the_deadline_is_killed_and_named() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let killed = std::sync::Arc::new(AtomicBool::new(false));
        let mut spawn = sleeping_spawn(killed.clone());
        let kill_flag = killed.clone();
        let mut kill = move |_child: &mut dyn super::super::run::ChildHandle| {
            kill_flag.store(true, Ordering::SeqCst);
        };
        let got = run_one_with(
            "srtstripper",
            "x.srt",
            "text",
            &mut spawn,
            std::time::Duration::from_millis(50),
            &|| false,
            &mut kill,
        );
        assert_eq!(
            got,
            Err("srtstripper failed: timed out after 50ms".to_string())
        );
        assert!(killed.load(Ordering::SeqCst), "the tree kill ran");
    }

    #[test]
    fn an_interrupt_kills_the_child_and_is_named() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let killed = std::sync::Arc::new(AtomicBool::new(false));
        let mut spawn = sleeping_spawn(killed.clone());
        let kill_flag = killed.clone();
        let mut kill = move |_child: &mut dyn super::super::run::ChildHandle| {
            kill_flag.store(true, Ordering::SeqCst);
        };
        let got = run_one_with(
            "srtstripper",
            "x.srt",
            "text",
            &mut spawn,
            std::time::Duration::from_secs(60),
            &|| true,
            &mut kill,
        );
        assert_eq!(got, Err("srtstripper failed: interrupted".to_string()));
        assert!(killed.load(Ordering::SeqCst), "the tree kill ran");
    }

    /// P03: a spewing helper's output is drained to EOF but kept only
    /// to the first mebibyte, and its PASS line still completes the run.
    #[test]
    fn a_spewing_stderr_is_drained_capped_and_the_pass_line_lands() {
        let mut reader: Box<dyn BufRead + Send> =
            Box::new(std::io::Cursor::new(vec![b'y'; 5 * 1024 * 1024]));
        assert_eq!(read_all(&mut *reader).len(), 1024 * 1024);
        let mut spawn = |_binary: &str, _args: &[String]| {
            Ok(Spawned {
                stdout: Box::new(std::io::Cursor::new(b"PASS: x -> out.txt\n".to_vec())),
                stderr: Box::new(std::io::Cursor::new(vec![b'y'; 5 * 1024 * 1024])),
                child: Box::new(OkChild(0)),
            })
        };
        assert_eq!(
            run_one("srtstripper", "x.srt", "text", &mut spawn).unwrap(),
            "out.txt"
        );
    }

    #[test]
    fn subs_written_counts_only_the_files_the_pass_touched() {
        let dir = scratch_dir("subs-written");
        write_file(&dir, "first.en.srt", b"1\n");
        write_file(&dir, "notes.txt", b"3\n");
        // a finished list item leaves its file in the past
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        let handle = std::fs::OpenOptions::new()
            .write(true)
            .open(std::path::Path::new(&dir).join("first.en.srt"))
            .unwrap();
        handle
            .set_times(std::fs::FileTimes::new().set_modified(old))
            .unwrap();
        drop(handle);
        let before = subs_snapshot(&dir);
        write_file(&dir, "second.en.srt", b"2\n");
        let names = file_names(&subs_written(&dir, &before));
        assert_eq!(names, vec!["second.en.srt".to_string()]);
        // a rewrite of a known name is this pass's work too
        write_file(&dir, "first.en.srt", b"1\n2\n");
        let names = file_names(&subs_written(&dir, &before));
        assert!(names.contains(&"first.en.srt".to_string()));
        assert!(!names.contains(&"notes.txt".to_string()));
    }

    fn file_names(paths: &[String]) -> Vec<String> {
        paths
            .iter()
            .map(|p| {
                std::path::Path::new(p)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect()
    }

    fn scratch_dir(tag: &str) -> String {
        let dir = std::env::temp_dir().join(format!("srt-strip-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.to_string_lossy().into_owned()
    }

    fn write_file(dir: &str, name: &str, body: &[u8]) {
        std::fs::write(std::path::Path::new(dir).join(name), body).unwrap();
    }
}
