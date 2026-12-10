//! The run seam (split out of exec.rs 2026-10-16, size pass): the
//! injectable `RunRt` surface the differential harness scripts whole
//! runs through, and the real implementation behind it - the spawn with
//! piped stdio, the raw KeyWatch escape reader, the kill tree, and the
//! Ctrl+C scope for the duration of one download call. Text moved
//! verbatim; behaviour unchanged.

use crate::tty;
use std::io::BufRead;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The child process surface one run uses, split like python's
/// `proc.stdout` / `proc.stderr` / `proc.poll()` / `proc.wait()`.
pub struct Spawned {
    pub stdout: Box<dyn BufRead + Send>,
    pub stderr: Box<dyn BufRead + Send>,
    pub child: Box<dyn ChildHandle>,
}

pub trait ChildHandle: Send {
    fn poll(&mut self) -> Option<i64>;
    fn wait(&mut self) -> i64;
    fn pid(&self) -> u32;
}

pub trait EscapeWatch {
    fn escape_hit(&mut self) -> bool;
}

/// The injectable process surface: the real instance spawns yt-dlp with
/// the posix `start_new_session=True` kill target and watches the raw
/// KeyWatch; the differential arm scripts spawn/poll/escape/kill.
pub type SpawnFn = Box<dyn FnMut(&str, &[String]) -> std::io::Result<Spawned>>;
pub type WatchFn = Box<dyn FnMut() -> Box<dyn EscapeWatch>>;
pub type KillFn = Box<dyn FnMut(&mut dyn ChildHandle)>;

pub struct RunRt {
    pub spawn: SpawnFn,
    pub watch: WatchFn,
    pub kill: KillFn,
    pub interrupted: Box<dyn FnMut() -> bool>,
    pub sleep_frame: Box<dyn FnMut()>,
    pub interrupt_scope: Option<InterruptScope>,
}

struct RealChild {
    child: std::process::Child,
}

/// Python reads the windows exit code unsigned; a signal death is the
/// negative signal number, like `Popen.returncode`.
pub fn exit_code(status: &std::process::ExitStatus) -> i64 {
    match status.code() {
        Some(code) => {
            #[cfg(windows)]
            {
                i64::from(code as u32)
            }
            #[cfg(not(windows))]
            {
                i64::from(code)
            }
        }
        None => {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                -(i64::from(status.signal().unwrap_or(0)))
            }
            #[cfg(not(unix))]
            {
                0
            }
        }
    }
}

impl ChildHandle for RealChild {
    fn poll(&mut self) -> Option<i64> {
        match self.child.try_wait() {
            Ok(Some(status)) => Some(exit_code(&status)),
            _ => None,
        }
    }

    fn wait(&mut self) -> i64 {
        match self.child.wait() {
            Ok(status) => exit_code(&status),
            Err(_) => -1,
        }
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }
}

struct RealWatch(tty::KeyWatch);

impl EscapeWatch for RealWatch {
    fn escape_hit(&mut self) -> bool {
        self.0.escape_hit()
    }
}

/// `subprocess.Popen([binary] + opts, stdout=PIPE, stderr=PIPE)` plus
/// `start_new_session=True` on posix (python builds the same argv; rust
/// keeps stdin inherited, like python's default).
fn spawn_real(binary: &str, opts: &[String]) -> std::io::Result<Spawned> {
    use std::process::Stdio;
    let mut cmd = Command::new(binary);
    cmd.args(opts);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // the kill target of `os.killpg(os.getpgid(pid))`; setsid and
        // setpgid(0,0) give the same pgroup for signal purposes
        cmd.process_group(0);
    }
    let mut child = cmd.spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("no stdout pipe"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| std::io::Error::other("no stderr pipe"))?;
    Ok(Spawned {
        stdout: Box::new(std::io::BufReader::new(stdout)),
        stderr: Box::new(std::io::BufReader::new(stderr)),
        child: Box::new(RealChild { child }),
    })
}

/// python `_kill_tree(proc)`: taskkill /F /T on windows, killpg SIGKILL
/// on posix, then wait (FR-11).
pub(super) fn kill_tree_real(child: &mut dyn ChildHandle) {
    let pid = child.pid();
    #[cfg(windows)]
    {
        use std::process::Stdio;
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(unix)]
    unsafe {
        let pgid = libc::getpgid(pid as i32);
        if pgid >= 0 {
            libc::killpg(pgid, libc::SIGKILL);
        }
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = pid;
    }
    child.wait();
}

/// How a bounded child wait ended: the exit code, the deadline, or the
/// interrupt predicate.
pub enum BoundedWait {
    Rc(i64),
    TimedOut,
    Interrupted,
}

/// Poll `child` to exit under a deadline, the media pass's discipline:
/// the interrupt predicate is checked every round, expiry or interrupt
/// kills the tree through `kill`, and a child that exits answers its
/// code. The caller owns the pipe drains and joins them after this
/// returns (the kill closes a real child's pipes).
pub fn wait_bounded(
    child: &mut dyn ChildHandle,
    timeout: Duration,
    interrupted: &dyn Fn() -> bool,
    kill: &mut dyn FnMut(&mut dyn ChildHandle),
) -> BoundedWait {
    let start = Instant::now();
    loop {
        if let Some(rc) = child.poll() {
            return BoundedWait::Rc(rc);
        }
        if interrupted() {
            kill(child);
            return BoundedWait::Interrupted;
        }
        if start.elapsed() >= timeout {
            kill(child);
            return BoundedWait::TimedOut;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// One pumped child line kept at most (P03): far above every line
/// yt-dlp prints, and the rest of an over-long line is discarded to
/// its newline instead of growing a buffer without bound.
pub const MAX_PUMP_LINE: usize = 64 * 1024;

/// The offered-track probe's whole stdout kept at most (P03): the
/// three fields it reads are well under a kilobyte.
pub const MAX_PROBE_OUTPUT: usize = 64 * 1024;

/// The first bytes kept of a drained helper output (P03): the
/// stripper and converter print a handful of lines.
pub const MAX_HELPER_OUTPUT: usize = 1024 * 1024;

/// Read one line into `out`, keeping at most `cap` bytes and consuming
/// the rest of an over-long line to its newline. Answers whether a
/// line was read (a final line without a newline counts); false is a
/// clean EOF with nothing read.
pub fn read_line_capped(
    reader: &mut dyn BufRead,
    out: &mut Vec<u8>,
    cap: usize,
) -> std::io::Result<bool> {
    out.clear();
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return Ok(!out.is_empty());
        }
        let newline = chunk.iter().position(|&b| b == b'\n').map(|i| i + 1);
        let take = newline.unwrap_or(chunk.len());
        if out.len() < cap {
            let keep = (cap - out.len()).min(take);
            out.extend_from_slice(&chunk[..keep]);
        }
        reader.consume(take);
        if newline.is_some() {
            return Ok(true);
        }
    }
}

/// Drain a helper's output to EOF, keeping the first `cap` bytes: the
/// child never blocks on a full pipe, and the kept text stays bounded.
pub fn read_all_capped(reader: &mut (dyn BufRead + Send), cap: usize) -> String {
    let mut bytes: Vec<u8> = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match std::io::Read::read(reader, &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if bytes.len() < cap {
                    let keep = (cap - bytes.len()).min(n);
                    bytes.extend_from_slice(&buf[..keep]);
                }
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Run one helper child to completion under a deadline (P06): both
/// pipes drained capped on their own threads, the child polled to the
/// deadline and killed through `kill` on expiry. Answers the success
/// flag and the held stdout on a normal exit; None on a spawn failure
/// or a timeout - exactly how the old unbounded `Command::output()`
/// callers answered a spawn failure.
pub fn output_bounded(
    binary: &str,
    args: &[String],
    timeout: Duration,
    spawn: &mut dyn FnMut(&str, &[String]) -> std::io::Result<Spawned>,
    kill: &mut dyn FnMut(&mut dyn ChildHandle),
) -> Option<(bool, String)> {
    let spawned = spawn(binary, args).ok()?;
    let Spawned {
        stdout,
        stderr,
        mut child,
    } = spawned;
    let stderr_text = std::thread::spawn(move || {
        let mut reader = stderr;
        read_all_capped(&mut *reader, MAX_HELPER_OUTPUT)
    });
    let stdout_text = std::thread::spawn(move || {
        let mut reader = stdout;
        read_all_capped(&mut *reader, MAX_HELPER_OUTPUT)
    });
    let outcome = wait_bounded(&mut *child, timeout, &|| false, kill);
    let stdout = stdout_text.join().unwrap_or_default();
    let _ = stderr_text.join().unwrap_or_default();
    match outcome {
        BoundedWait::Rc(rc) => Some((rc == 0, stdout)),
        BoundedWait::TimedOut | BoundedWait::Interrupted => None,
    }
}

/// `output_bounded` over the real spawn and the real tree kill.
pub fn output_bounded_real(
    binary: &str,
    args: &[String],
    timeout: Duration,
) -> Option<(bool, String)> {
    let mut spawn = spawn_real;
    let mut kill = kill_tree_real;
    output_bounded(binary, args, timeout, &mut spawn, &mut kill)
}

static INTERRUPT_SEEN: AtomicBool = AtomicBool::new(false);

/// Whether a Ctrl+C has been seen since the last download run armed the
/// handler. The updater's `-U` child inherits the terminal, so python's
/// `except KeyboardInterrupt` around `subprocess.call` is checked the
/// same way here.
pub fn interrupt_pending() -> bool {
    INTERRUPT_SEEN.load(Ordering::SeqCst)
}

/// Set or clear the Ctrl+C flag without a real signal: the differential
/// harness scripts a Ctrl+C during the updater's `-U` child, and there
/// is no console to press one on.
pub fn set_interrupt(seen: bool) {
    INTERRUPT_SEEN.store(seen, Ordering::SeqCst);
}

#[cfg(unix)]
extern "C" fn sigint_handler(_sig: libc::c_int) {
    INTERRUPT_SEEN.store(true, Ordering::SeqCst);
}

/// The console handler claims only a Ctrl+C or Ctrl+Break (flag + 1):
/// every other event answers 0 so the default termination proceeds
/// instead of being swallowed mid-download.
#[cfg(windows)]
unsafe extern "system" fn ctrl_handler(ctrl_type: u32) -> i32 {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT};
    if ctrl_type == CTRL_C_EVENT || ctrl_type == CTRL_BREAK_EVENT {
        INTERRUPT_SEEN.store(true, Ordering::SeqCst);
        1
    } else {
        0
    }
}

/// Ctrl+C during a download run: python raises KeyboardInterrupt in its
/// poll loop; the port sets a flag from the SIGINT / console handler and
/// the loop lands in the same `cancelled` branch. Installed for the
/// duration of one download call and restored on drop (python's handler
/// is the interpreter default, so the terminal mode restore the
/// `finally` performs stays the only cleanup needed).
pub struct InterruptScope {
    #[cfg(unix)]
    previous: libc::sigaction,
}

impl InterruptScope {
    pub fn install() -> Self {
        INTERRUPT_SEEN.store(false, Ordering::SeqCst);
        #[cfg(unix)]
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = sigint_handler as *const () as usize;
            action.sa_flags = 0;
            libc::sigemptyset(&mut action.sa_mask);
            let mut previous: libc::sigaction = std::mem::zeroed();
            libc::sigaction(libc::SIGINT, &action, &mut previous);
            Self { previous }
        }
        #[cfg(windows)]
        {
            unsafe {
                windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(ctrl_handler), 1);
            }
            Self {}
        }
        #[cfg(not(any(unix, windows)))]
        {
            Self {}
        }
    }
}

impl Drop for InterruptScope {
    fn drop(&mut self) {
        #[cfg(unix)]
        unsafe {
            libc::sigaction(libc::SIGINT, &self.previous, std::ptr::null_mut());
        }
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(ctrl_handler), 0);
        }
    }
}

/// The child poll cadence in the download loop (audit perf 5): 10 ms
/// keeps the escape and the Ctrl+C reactions near-instant; the 0.1 s
/// tick added a tenth of a second of pure sleep per poll round.
const POLL_SECS: f64 = 0.01;

impl RunRt {
    /// The production runtime: a real spawn, a raw KeyWatch, the real
    /// kill tree, the Ctrl+C flag and the 10 ms child poll sleep.
    pub fn real() -> Self {
        Self {
            spawn: Box::new(spawn_real),
            watch: Box::new(|| Box::new(RealWatch(tty::KeyWatch::new())) as Box<dyn EscapeWatch>),
            kill: Box::new(kill_tree_real),
            interrupted: Box::new(interrupt_pending),
            sleep_frame: Box::new(|| std::thread::sleep(Duration::from_secs_f64(POLL_SECS))),
            interrupt_scope: Some(InterruptScope::install()),
        }
    }
}

#[cfg(test)]
mod bounded_output_tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A child that never exits until the kill flag lands (P06).
    struct SleepChild(Arc<AtomicBool>);

    impl ChildHandle for SleepChild {
        fn poll(&mut self) -> Option<i64> {
            if self.0.load(Ordering::SeqCst) {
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

    struct DoneChild(i64);

    impl ChildHandle for DoneChild {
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
    fn a_sleeping_helper_times_out_killed_and_answers_none() {
        let killed = Arc::new(AtomicBool::new(false));
        let spawn_flag = killed.clone();
        let mut spawn = move |_binary: &str, _args: &[String]| {
            Ok(Spawned {
                stdout: Box::new(std::io::Cursor::new(Vec::new())),
                stderr: Box::new(std::io::Cursor::new(Vec::new())),
                child: Box::new(SleepChild(spawn_flag.clone())),
            })
        };
        let kill_flag = killed.clone();
        let mut kill = move |_child: &mut dyn ChildHandle| {
            kill_flag.store(true, Ordering::SeqCst);
        };
        let started = Instant::now();
        let got = output_bounded(
            "sleeper",
            &["60".to_string()],
            Duration::from_millis(50),
            &mut spawn,
            &mut kill,
        );
        assert_eq!(got, None);
        assert!(killed.load(Ordering::SeqCst), "the tree kill ran");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the deadline, not the sleeper, ended the wait"
        );
    }

    #[test]
    fn a_finished_helper_answers_its_stdout_and_success() {
        let mut spawn = |_binary: &str, _args: &[String]| {
            Ok(Spawned {
                stdout: Box::new(std::io::Cursor::new(b"picked\n".to_vec())),
                stderr: Box::new(std::io::Cursor::new(Vec::new())),
                child: Box::new(DoneChild(0)),
            })
        };
        let mut kill = |_child: &mut dyn ChildHandle| {};
        let got = output_bounded("helper", &[], Duration::from_secs(5), &mut spawn, &mut kill);
        assert_eq!(got, Some((true, "picked\n".to_string())));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT};

    #[test]
    fn ctrl_handler_claims_only_c_and_break() {
        unsafe {
            set_interrupt(false);
            assert_eq!(ctrl_handler(CTRL_C_EVENT), 1);
            assert!(interrupt_pending(), "a ctrl+c sets the flag");
            set_interrupt(false);
            assert_eq!(ctrl_handler(CTRL_BREAK_EVENT), 1);
            assert!(interrupt_pending(), "a ctrl+break sets the flag");
            set_interrupt(false);
            assert_eq!(ctrl_handler(CTRL_CLOSE_EVENT), 0);
            assert!(!interrupt_pending(), "other events stay default");
        }
    }
}
