//! The markdown conversion run (A2): the bundled converter runs once
//! per input in its `--target` form alone, so the html lands beside
//! the markdown. The bundled converter build prints nothing and its
//! exit code proves nothing (from a shell it may not even arrive), so
//! the caller verifies by the html's existence after deleting any
//! stale copy before the spawn; this seam only starts the process and
//! drains its pipes. The spawn goes through the same injected closure
//! as the srtstripper, so tests script a fake converter on every
//! platform, including runners that cannot execute the Windows exe.

use super::run::Spawned;
use std::io::BufRead;

/// Whether `path` names an existing markdown file: a regular file
/// whose extension is `.md` or `.txt`, case-insensitive (the
/// converter's own accepted set).
pub fn is_markdown_file(path: &str) -> bool {
    let ext_ok = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("txt"));
    ext_ok
        && std::fs::metadata(path)
            .map(|m| m.is_file())
            .unwrap_or(false)
}

/// The html path beside an input: the input with its extension
/// replaced by `.html`.
pub fn html_path(input: &str) -> String {
    std::path::Path::new(input)
        .with_extension("html")
        .to_string_lossy()
        .into_owned()
}

fn read_all(reader: &mut (dyn BufRead + Send)) -> String {
    super::run::read_all_capped(reader, super::run::MAX_HELPER_OUTPUT)
}

/// The converter deadline (P02): far above every legitimate
/// conversion, and a timeout answers an error instead of hanging the
/// list run.
const RUN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

/// One converter run over one file through the spawn seam: the binary
/// plus `--target <input>`, both pipes drained while the child is
/// polled to the deadline. The exit code and any output are discarded -
/// existence of the html is the caller's proof. Err when the process
/// could not start, timed out, or was interrupted.
pub fn run_one(
    binary: &str,
    input: &str,
    spawn: &mut dyn FnMut(&str, &[String]) -> std::io::Result<Spawned>,
) -> Result<(), String> {
    let mut kill = super::run::kill_tree_real;
    run_one_with(
        binary,
        input,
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
    spawn: &mut dyn FnMut(&str, &[String]) -> std::io::Result<Spawned>,
    timeout: std::time::Duration,
    interrupted: &dyn Fn() -> bool,
    kill: &mut dyn FnMut(&mut dyn super::run::ChildHandle),
) -> Result<(), String> {
    let args = vec!["--target".to_string(), input.to_string()];
    let spawned = match spawn(binary, &args) {
        Ok(spawned) => spawned,
        Err(e) => return Err(format!("mdconvert failed: could not start: {e}")),
    };
    let Spawned {
        mut stdout,
        mut stderr,
        mut child,
    } = spawned;
    let stderr_text = std::thread::spawn(move || read_all(stderr.as_mut()));
    let stdout_text = std::thread::spawn(move || read_all(stdout.as_mut()));
    let outcome = super::run::wait_bounded(&mut *child, timeout, interrupted, kill);
    let _ = stdout_text.join().unwrap_or_default();
    let _ = stderr_text.join().unwrap_or_default();
    match outcome {
        super::run::BoundedWait::Rc(_) => Ok(()),
        super::run::BoundedWait::TimedOut => {
            Err(format!("mdconvert failed: timed out after {timeout:?}"))
        }
        super::run::BoundedWait::Interrupted => Err("mdconvert failed: interrupted".to_string()),
    }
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

    #[test]
    fn run_one_passes_target_alone_and_ignores_the_exit_code() {
        let seen = std::rc::Rc::<std::cell::RefCell<Vec<(String, Vec<String>)>>>::default();
        let seen2 = std::rc::Rc::clone(&seen);
        let mut spawn = move |binary: &str, args: &[String]| -> std::io::Result<Spawned> {
            seen2.borrow_mut().push((binary.to_string(), args.to_vec()));
            Ok(Spawned {
                stdout: Box::new(std::io::Cursor::new(Vec::new())),
                stderr: Box::new(std::io::Cursor::new(Vec::new())),
                // a nonzero exit still answers Ok: the exit code of
                // the converter build proves nothing either way
                child: Box::new(OkChild(7)),
            })
        };
        assert_eq!(
            run_one("converter.exe", "/in/a.md", &mut spawn),
            Ok(()),
            "the run started; the html decides"
        );
        assert_eq!(
            *seen.borrow(),
            vec![(
                "converter.exe".to_string(),
                vec!["--target".to_string(), "/in/a.md".to_string()]
            )]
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

    #[test]
    fn a_child_past_the_deadline_is_killed_and_named() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let killed = std::sync::Arc::new(AtomicBool::new(false));
        let spawn_flag = killed.clone();
        let mut spawn = move |_binary: &str, _args: &[String]| -> std::io::Result<Spawned> {
            Ok(Spawned {
                stdout: Box::new(std::io::Cursor::new(Vec::new())),
                stderr: Box::new(std::io::Cursor::new(Vec::new())),
                child: Box::new(SleepChild(spawn_flag.clone())),
            })
        };
        let kill_flag = killed.clone();
        let mut kill = move |_child: &mut dyn super::super::run::ChildHandle| {
            kill_flag.store(true, Ordering::SeqCst);
        };
        let got = run_one_with(
            "converter.exe",
            "a.md",
            &mut spawn,
            std::time::Duration::from_millis(50),
            &|| false,
            &mut kill,
        );
        assert_eq!(
            got,
            Err("mdconvert failed: timed out after 50ms".to_string())
        );
        assert!(killed.load(Ordering::SeqCst), "the tree kill ran");
    }

    /// P03: a spewing converter's output is drained to EOF but kept
    /// only to the first mebibyte.
    #[test]
    fn read_all_keeps_only_the_first_mib() {
        let mut reader: Box<dyn BufRead + Send> =
            Box::new(std::io::Cursor::new(vec![b'z'; 5 * 1024 * 1024]));
        assert_eq!(read_all(&mut *reader).len(), 1024 * 1024);
    }

    #[test]
    fn run_one_reports_a_start_failure() {
        let mut spawn = |_binary: &str, _args: &[String]| -> std::io::Result<Spawned> {
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no exe"))
        };
        let got = run_one("converter.exe", "a.md", &mut spawn);
        assert!(
            got.unwrap_err()
                .starts_with("mdconvert failed: could not start")
        );
    }
}
