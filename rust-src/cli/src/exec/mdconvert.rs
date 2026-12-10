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
    let mut text = String::new();
    let mut buf = String::new();
    loop {
        buf.clear();
        match reader.read_line(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => text.push_str(&buf),
        }
    }
    text
}

/// One converter run over one file through the spawn seam: the binary
/// plus `--target <input>`, both pipes drained, then waited on. The
/// exit code and any output are discarded - existence of the html is
/// the caller's proof. Err only when the process could not start.
pub fn run_one(
    binary: &str,
    input: &str,
    spawn: &mut dyn FnMut(&str, &[String]) -> std::io::Result<Spawned>,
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
    let _ = read_all(stdout.as_mut());
    let _ = stderr_text.join().unwrap_or_default();
    let _ = child.wait();
    Ok(())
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
