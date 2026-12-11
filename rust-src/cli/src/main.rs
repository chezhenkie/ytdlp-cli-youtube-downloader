//! ytsumrizer - native binary.
//!
//! Phase 8 wires the updaters: `--update` runs
//! python's `update_all`, menu item 12 runs it inside the session, the
//! menu start runs the once-a-day auto-update check, and the self-update
//! gates the new image on its own `--selftest` (which refuses until
//! phase 9, so an install attempt is inert by construction). The
//! network is ureq behind the `net::HttpRt` seam; `src/main.rs` never
//! dials anything itself.

use std::process::ExitCode;

use ytsumrizer::VERSION;
use ytsumrizer::cli_args::{self, Outcome};
use ytsumrizer::clipboard;
use ytsumrizer::config::{self, LoadOutcome, Obj, Value};
use ytsumrizer::exec;
use ytsumrizer::menu::{self, MenuErr};
use ytsumrizer::net::UreqHttp;
use ytsumrizer::resolve;
use ytsumrizer::selftest;
use ytsumrizer::term::{self, A_AMBER};
use ytsumrizer::tty::{self, Out};
use ytsumrizer::update::{self, UpdErr, UpdateCtx};

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(msg) => {
            tty::write_stderr(&format!("ytsumrizer: {msg}\n"));
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mut argv = std::env::args();
    let arg0 = argv.next().unwrap_or_default();
    let args: Vec<String> = argv.collect();
    // python's prog: os.path.basename(sys.argv[0])
    let prog = std::path::Path::new(&arg0)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| arg0.clone());
    let width = cli_args::cli_width();
    let invocation = match cli_args::parse(&prog, &args, width) {
        Outcome::Help(text) => {
            print_stdout(&text)?;
            return Ok(ExitCode::SUCCESS);
        }
        Outcome::Error(text) => {
            tty::write_stderr(&text);
            return Ok(ExitCode::from(2));
        }
        Outcome::Parsed(invocation) => invocation,
    };

    let root = resolve::real_root()?;
    let is_windows = cfg!(windows);
    let use_color = tty::stdout_is_tty();
    let config_path = resolve::py_path_join(&root, "config/settings.json");
    let shared = tty::SharedOut::new(tty::StdoutOut::new());
    // FR-13: the image a previous install renamed aside goes now, on the
    // first start that is not the one that replaced it
    update::remove_previous_image(&self_path());
    let mut settings = load_and_announce(&config_path, use_color, &shared)?;

    // python's dispatch order: --check, --selftest, --update, url, menu
    if invocation.check {
        return run_check(&settings, &root, is_windows);
    }
    if invocation.selftest {
        let mut shared = tty::SharedOut::new(tty::StdoutOut::new());
        let rc = selftest::run_selftest(VERSION, &root, &config_path, &self_path(), &mut shared);
        return Ok(ExitCode::from(rc as u8));
    }
    if invocation.update {
        return Ok(run_update(
            &mut settings,
            &root,
            is_windows,
            use_color,
            &shared,
        ));
    }
    if invocation.summary
        && let Some(copy_to) = &invocation.copy_to
    {
        // the parser rejected every combination beside this mode, and
        // apply_overrides never runs here: stored settings are untouched
        return Ok(run_summary_list(
            &settings,
            &invocation.urls,
            copy_to,
            &root,
            is_windows,
            use_color,
            &shared,
        ));
    }
    if invocation.mdconvert {
        return Ok(run_mdconvert(
            &invocation.urls,
            &root,
            is_windows,
            use_color,
            &shared,
        ));
    }
    if invocation.convertok {
        return Ok(run_convertok(
            &settings,
            &invocation.urls,
            &root,
            is_windows,
            use_color,
            &shared,
        ));
    }
    if invocation.urls.len() == 1
        && !invocation.menu
        && !invocation.summary
        && !invocation.mdconvert
        && !invocation.convertok
    {
        // the overrides belong to this run; the menu path never sees them,
        // so a saved settings file cannot pick up a transient mode or path
        apply_overrides(&mut settings, &invocation);
        return Ok(run_quick(
            &settings,
            &invocation.urls[0],
            &root,
            is_windows,
            use_color,
            &shared,
        ));
    }
    run_menu(settings, &root, is_windows, use_color, &config_path, shared)
}

/// `load_settings` plus python's two announcement forms: the unreadable
/// line plain, the coercion notes amber when stdout is a tty.
fn load_and_announce(
    config_path: &str,
    use_color: bool,
    shared: &tty::SharedOut,
) -> Result<Obj, String> {
    let mut out = shared.clone();
    match config::load_settings(std::path::Path::new(config_path)).map_err(|e| e.to_string())? {
        LoadOutcome::Loaded { settings, notes } => {
            for note in &notes {
                out.write("  ");
                out.write(&term::c(use_color, A_AMBER, &format!("note: {note}")));
                out.write("\n");
            }
            out.flush();
            Ok(settings)
        }
        LoadOutcome::Unreadable { settings, message } => {
            out.write(&message);
            out.write("\n");
            out.flush();
            Ok(settings)
        }
    }
}

/// `apply_overrides`: one-shot overrides mutate the in-memory settings
/// only (FR-3) and only on the quick path; the menu decides its own mode.
fn apply_overrides(s: &mut Obj, inv: &cli_args::Invocation) {
    if inv.audio {
        config::set(s, "run_mode", Value::Str("audio only".to_string()));
    }
    if let Some(format) = &inv.format {
        config::set(s, "video_container", Value::Str(format.clone()));
    }
    if let Some(resolution) = &inv.resolution {
        config::set(s, "video_resolution", Value::Str(resolution.clone()));
    }
    if let Some(af) = &inv.af {
        config::set(s, "audio_format", Value::Str(af.clone()));
    }
    if let Some(outdir) = &inv.outdir {
        config::set(s, "output_dir", Value::Str(outdir.clone()));
    }
    if inv.subs {
        config::set(s, "subtitles", Value::Bool(true));
    }
    if inv.playlist {
        config::set(s, "playlist", Value::Bool(true));
    }
    if let Some(template) = &inv.template {
        config::set(s, "filename_template", Value::Str(template.clone()));
    }
}

/// `--check` (phase 4, G4): the seven diagnostic lines.
fn run_check(settings: &Obj, root: &str, is_windows: bool) -> Result<ExitCode, String> {
    let env = resolve::env_map_from_process();
    let home = resolve::home_from_process(&env)?;
    let platform = resolve::host_platform();
    let bin_dir = resolve::py_path_join(root, "bin");
    let config_path = resolve::py_path_join(root, "config/settings.json");
    let (win_desktop, win_downloads) = shell_folders(&env);
    let config_exists = std::fs::metadata(&config_path).is_ok();
    let world = resolve::CheckWorld {
        platform: &platform,
        root,
        bin_dir: &bin_dir,
        config_path: &config_path,
        config_exists,
        saved: settings,
        is_windows,
        home: &home,
        env: &env,
        win_desktop: win_desktop.as_deref(),
        win_downloads: win_downloads.as_deref(),
    };
    let which_memo = std::rc::Rc::new(std::cell::RefCell::new(WhichHits::new()));
    let mut which = which_closure(&which_memo);
    let mut version_cache = resolve::VersionCache::default();
    let mut probe = |binary: &str| {
        let mtime = resolve::mtime_seconds(binary);
        resolve::probe_version(binary, mtime, &mut version_cache, &mut |b, f| {
            resolve::spawn_version_probe(b, f)
        })
    };
    let lines = resolve::show_check(&world, &mut which, &mut probe).map_err(|e| e.to_string())?;
    let shared = tty::SharedOut::new(tty::StdoutOut::new());
    let mut sink = shared.clone();
    for line in &lines {
        sink.write(line);
        sink.write("\n");
    }
    sink.flush();
    Ok(ExitCode::SUCCESS)
}

/// The URL quick mode: python's `main()` fast path - dispatch straight to
/// `do_download` and exit with its rc (`sys.exit(rc)`).
fn run_quick(
    settings: &Obj,
    url: &str,
    root: &str,
    is_windows: bool,
    use_color: bool,
    shared: &tty::SharedOut,
) -> ExitCode {
    let env = resolve::env_map_from_process();
    let home = resolve::home_from_env(&env).unwrap_or_default();
    let (win_desktop, win_downloads) = shell_folders(&env);
    let auto = resolve::auto_outdir_lookup(
        is_windows,
        win_desktop.as_deref(),
        win_downloads.as_deref(),
        &home,
        &env,
    )
    .ok()
    .flatten();
    let mut out = shared.clone();
    let mut reader = tty::TtyReader::new();
    let cache = std::rc::Rc::new(std::cell::RefCell::new(resolve::VersionCache::default()));
    let mut probe = probe_closure(&cache);
    let which_memo = std::rc::Rc::new(std::cell::RefCell::new(WhichHits::new()));
    let mut which = which_closure(&which_memo);
    let mut ctx = exec::DownloadCtx {
        root,
        is_windows,
        use_color,
        stdin_tty: tty::stdin_is_tty(),
        sink: shared.sink(),
        out: &mut out,
        reader: &mut reader,
        auto: auto.as_deref(),
        probe: &mut probe,
        which: &mut which,
    };
    let mut rt = exec::RunRt::real();
    let rc = exec::do_download(settings, url, &mut ctx, &mut rt);
    // python's `sys.exit(rc)`: -1 lands as 255 on posix and 0xFFFFFFFF
    // on windows (measured 2026-10-15)
    std::process::exit(rc);
}

/// The `-s/--summary` list mode: every url through the non-interactive
/// summary core into the copy folder; the final code is the list's
/// first nonzero rc (130 and -1 stop and map like the quick path).
fn run_summary_list(
    settings: &Obj,
    urls: &[String],
    copy_to: &str,
    root: &str,
    is_windows: bool,
    use_color: bool,
    shared: &tty::SharedOut,
) -> ExitCode {
    let env = resolve::env_map_from_process();
    let home = resolve::home_from_env(&env).unwrap_or_default();
    let (win_desktop, win_downloads) = shell_folders(&env);
    let auto = resolve::auto_outdir_lookup(
        is_windows,
        win_desktop.as_deref(),
        win_downloads.as_deref(),
        &home,
        &env,
    )
    .ok()
    .flatten();
    let mut out = shared.clone();
    let mut reader = tty::TtyReader::new();
    let cache = std::rc::Rc::new(std::cell::RefCell::new(resolve::VersionCache::default()));
    let mut probe = probe_closure(&cache);
    let which_memo = std::rc::Rc::new(std::cell::RefCell::new(WhichHits::new()));
    let mut which = which_closure(&which_memo);
    let mut ctx = exec::DownloadCtx {
        root,
        is_windows,
        use_color,
        stdin_tty: tty::stdin_is_tty(),
        sink: shared.sink(),
        out: &mut out,
        reader: &mut reader,
        auto: auto.as_deref(),
        probe: &mut probe,
        which: &mut which,
    };
    let mut rt = exec::RunRt::real();
    let rc = exec::do_summary_list(settings, urls, copy_to, &mut ctx, &mut rt);
    ExitCode::from(rc as u8)
}

/// The `--mdconvert`/`-md` mode: every markdown path through the
/// bundled converter beside the cli. Settings load before this
/// dispatch like every non-help mode, so load announcements may
/// print, but no setting value is read and nothing is written; the
/// parser rejected every combination beside this mode.
fn run_mdconvert(
    inputs: &[String],
    root: &str,
    is_windows: bool,
    use_color: bool,
    shared: &tty::SharedOut,
) -> ExitCode {
    let mut out = shared.clone();
    let mut reader = tty::TtyReader::new();
    let cache = std::rc::Rc::new(std::cell::RefCell::new(resolve::VersionCache::default()));
    let mut probe = probe_closure(&cache);
    let which_memo = std::rc::Rc::new(std::cell::RefCell::new(WhichHits::new()));
    let mut which = which_closure(&which_memo);
    let mut ctx = exec::DownloadCtx {
        root,
        is_windows,
        use_color,
        stdin_tty: tty::stdin_is_tty(),
        sink: shared.sink(),
        out: &mut out,
        reader: &mut reader,
        auto: None,
        probe: &mut probe,
        which: &mut which,
    };
    let mut rt = exec::RunRt::real();
    let rc = exec::do_mdconvert_list(inputs, &mut ctx, &mut rt);
    ExitCode::from(rc as u8)
}

/// The `--convertok` mode: delete the downloads-folder files for the
/// given paths, resolved over the loaded settings exactly as the
/// summary run resolved them (the parser rejected overrides beside
/// this mode, so the two calls cannot disagree). Nothing outside
/// that folder is deleted.
fn run_convertok(
    settings: &Obj,
    inputs: &[String],
    root: &str,
    is_windows: bool,
    use_color: bool,
    shared: &tty::SharedOut,
) -> ExitCode {
    let env = resolve::env_map_from_process();
    let home = resolve::home_from_env(&env).unwrap_or_default();
    let (win_desktop, win_downloads) = shell_folders(&env);
    let auto = resolve::auto_outdir_lookup(
        is_windows,
        win_desktop.as_deref(),
        win_downloads.as_deref(),
        &home,
        &env,
    )
    .ok()
    .flatten();
    let mut out = shared.clone();
    let mut reader = tty::TtyReader::new();
    let cache = std::rc::Rc::new(std::cell::RefCell::new(resolve::VersionCache::default()));
    let mut probe = probe_closure(&cache);
    let which_memo = std::rc::Rc::new(std::cell::RefCell::new(WhichHits::new()));
    let mut which = which_closure(&which_memo);
    let mut ctx = exec::DownloadCtx {
        root,
        is_windows,
        use_color,
        stdin_tty: tty::stdin_is_tty(),
        sink: shared.sink(),
        out: &mut out,
        reader: &mut reader,
        auto: auto.as_deref(),
        probe: &mut probe,
        which: &mut which,
    };
    let rc = exec::do_convertok_list(inputs, settings, &mut ctx);
    ExitCode::from(rc as u8)
}

/// `probe_version` behind python's one module memo: an Rc of the cache
/// lets the menu session's downloads and updater runs answer from the
/// same map (a batch of two downloads must not spawn `--version` twice,
/// which the piped session transcripts pin), while `--url` holds one
/// call's worth. A hit answers from the map; a miss spawns and stores.
fn probe_closure(
    cache: &std::rc::Rc<std::cell::RefCell<resolve::VersionCache>>,
) -> impl FnMut(&str) -> (String, i64) {
    let cache = std::rc::Rc::clone(cache);
    move |binary: &str| {
        let mut memo = cache.borrow_mut();
        let mtime = resolve::mtime_seconds(binary);
        resolve::probe_version(binary, mtime, &mut memo, &mut |b, f| {
            resolve::spawn_version_probe(b, f)
        })
    }
}

/// The `which` answer map one memo holds (audit perf 6): the query set
/// is a handful of program names per session. Hits only (P59): a miss
/// is never stored, so a binary installed by an in-session update is
/// found on the next lookup without a restart.
type WhichHits = std::collections::HashMap<String, String>;

/// The `which` memo behind one map per menu session (audit perf 6):
/// the download half and the updater half answer from the same map,
/// like the probe memo above.
fn which_closure(
    hits: &std::rc::Rc<std::cell::RefCell<WhichHits>>,
) -> impl FnMut(&str) -> Option<String> {
    let hits = std::rc::Rc::clone(hits);
    move |cmd: &str| memoized_which(&hits, cmd, resolve::which_from_process)
}

/// One memo lookup: a stored hit answers from the map, anything else
/// resolves through `resolve` and is stored only when it hits.
fn memoized_which(
    hits: &std::cell::RefCell<WhichHits>,
    cmd: &str,
    resolve: impl FnOnce(&str) -> Option<String>,
) -> Option<String> {
    if let Some(hit) = hits.borrow().get(cmd) {
        return Some(hit.clone());
    }
    let hit = resolve(cmd);
    if let Some(path) = &hit {
        hits.borrow_mut().insert(cmd.to_string(), path.clone());
    }
    hit
}

/// `self_path()`: python's `CLI_SELF_PATH`, the file this image runs
/// from. `canonicalize` answers windows' verbatim `\\?\` spelling, so
/// the prefix is dropped - python's `Path.resolve()` never shows it, and
/// the install's messages print this path.
fn self_path() -> String {
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::canonicalize(&p).ok())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    match path.strip_prefix(r"\\?\") {
        Some(rest) => rest.to_string(),
        None => path,
    }
}

/// One updater run with the production world. `mode` is python's own
/// split: `Check` is the menu start's quiet `auto_update_check(s)`,
/// `All` is `update_all(s)` (`--update` and menu item 12). The fresh
/// agent and memo per call match `probe_closure`'s
/// note; an agent is a config clone plus a connection pool, and both
/// updater paths are one-shot.
#[derive(Clone, Copy, PartialEq)]
enum UpdMode {
    Check,
    All,
}

/// The updater gate deadline (P12): the staged image's `--selftest`
/// and the `-U` call each get 60 s; a hung image answers failure
/// (never success) with its tree killed, never an unbounded wait.
const GATE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// One bounded child run for the updater gates: spawn with discarded
/// output (the old `.status()` shape), poll to the deadline, and on
/// expiry or a poll error kill the whole tree and answer -1, exactly
/// like a spawn failure. Exit 0 within the deadline stays the gate's
/// meaning; the exit code otherwise passes through like `.status()`.
fn status_bounded(binary: &str, args: &[String], timeout: std::time::Duration) -> i64 {
    let mut cmd = std::process::Command::new(binary);
    cmd.args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // own process group, so the expiry kill takes the child's
        // whole tree and never signals this process's group
        cmd.process_group(0);
    }
    // Retried a few times before answering failure: a single transient
    // spawn error under load once answered a finished gate -1 in CI.
    // A genuinely missing binary still answers -1 after the tries.
    let mut child = {
        let mut tries = 0;
        loop {
            match cmd.spawn() {
                Ok(child) => break child,
                Err(_) => {
                    tries += 1;
                    if tries >= 3 {
                        return -1;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        }
    };
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return exec::exit_code(&status),
            // Still running, or a transient wait error: both keep
            // polling until the deadline, like RealChild::poll.
            _ => {
                if std::time::Instant::now() >= deadline {
                    resolve::kill_probe_tree(&mut child);
                    return -1;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
    }
}

fn updater_run(
    s: &mut Obj,
    mode: UpdMode,
    world: UpdWorld,
    io: &mut menu::Io,
) -> Result<bool, UpdErr> {
    let UpdWorld {
        root,
        platform,
        arch,
        self_path,
        is_windows,
        use_color,
        sink,
        cache,
        which_memo,
    } = world;
    let mut http = UreqHttp::new();
    let mut probe = probe_closure(&cache);
    let mut selftest =
        |binary: &str| status_bounded(binary, &["--selftest".to_string()], GATE_TIMEOUT);
    let mut call = |binary: &str, args: &[String]| status_bounded(binary, args, GATE_TIMEOUT);
    let mut now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0)
    };
    let mut which = which_closure(&which_memo);
    let mut ctx = UpdateCtx {
        platform: &platform,
        arch,
        self_path: &self_path,
        root: &root,
        is_windows,
        use_color,
        stdin_tty: tty::stdin_is_tty(),
        sink,
        http: &mut http,
        probe: &mut probe,
        selftest: &mut selftest,
        call: &mut call,
        now: &mut now,
        which: &mut which,
        out: io.out,
        reader: io.reader,
    };
    match mode {
        // Check is only the menu start, which is python's quiet
        // `auto_update_check(s)`; All is `update_all(s)`
        UpdMode::Check => update::auto_update_check(s, false, &mut ctx),
        UpdMode::All => update::update_all(s, &mut ctx),
    }
}

/// The updater's world, owned so both menu closures can build one. The
/// memo is shared behind an Rc so the session's downloads and updater
/// runs answer from python's one module memo: a post-update probe is a
/// fresh spawn only when the mtime moved, whichever half asks.
#[derive(Clone)]
struct UpdWorld {
    root: String,
    platform: String,
    arch: &'static str,
    self_path: String,
    is_windows: bool,
    use_color: bool,
    sink: tty::SharedSink,
    cache: std::rc::Rc<std::cell::RefCell<resolve::VersionCache>>,
    /// One which memo per menu session: the download half and the
    /// updater half answer from the same map (audit perf 6).
    which_memo: std::rc::Rc<std::cell::RefCell<WhichHits>>,
}

impl UpdWorld {
    fn new(root: &str, is_windows: bool, use_color: bool, shared: &tty::SharedOut) -> Self {
        Self {
            root: root.to_string(),
            platform: resolve::host_platform(),
            arch: std::env::consts::ARCH,
            self_path: self_path(),
            is_windows,
            use_color,
            sink: shared.sink(),
            cache: std::rc::Rc::new(std::cell::RefCell::new(resolve::VersionCache::default())),
            which_memo: std::rc::Rc::new(std::cell::RefCell::new(WhichHits::new())),
        }
    }
}

/// `--update`: python's non-interactive form of item 12 (FR-15),
/// `return 0 if update_all(s) else 1`.
fn run_update(
    settings: &mut Obj,
    root: &str,
    is_windows: bool,
    use_color: bool,
    shared: &tty::SharedOut,
) -> ExitCode {
    let mut out = shared.clone();
    let mut reader = tty::TtyReader::new();
    let mut io = menu::Io {
        out: &mut out,
        reader: &mut reader,
    };
    let world = UpdWorld::new(root, is_windows, use_color, shared);
    match updater_run(settings, UpdMode::All, world, &mut io) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(UpdErr::Eof) => exit_one("input ended inside the update prompt"),
        Err(UpdErr::Interrupted) => exit_one("cancelled"),
    }
}

/// The interactive menu (phase 6, G6) with the phase-7 downloader wired.
fn run_menu(
    settings: Obj,
    root: &str,
    is_windows: bool,
    use_color: bool,
    config_path: &str,
    shared: tty::SharedOut,
) -> Result<ExitCode, String> {
    let mut settings = settings;
    let env = resolve::env_map_from_process();
    let home = resolve::home_from_env(&env).unwrap_or_default();
    let (win_desktop, win_downloads) = shell_folders(&env);
    let mut outdir_cache = resolve::OutdirCache::default();
    let auto = outdir_cache
        .get(|| {
            resolve::auto_outdir_lookup(
                is_windows,
                win_desktop.as_deref(),
                win_downloads.as_deref(),
                &home,
                &env,
            )
        })
        .map_err(|e| e.to_string())?;

    let mut out = shared.clone();
    let mut reader = tty::TtyReader::new();
    // python's probe version memo is one for the process: the download
    // half and the updater half of one session answer from the same map
    let memo = std::rc::Rc::new(std::cell::RefCell::new(resolve::VersionCache::default()));
    // audit perf 6: the which lookups share one memo the same way, so a
    // batch of downloads answers node/yt-dlp/srtstripper/ffmpeg from
    // one PATH scan each
    let which_memo = std::rc::Rc::new(std::cell::RefCell::new(WhichHits::new()));
    let world = menu::World {
        version: ytsumrizer::VERSION,
        root,
        config_path,
        is_windows,
        use_color,
        stdin_tty: tty::stdin_is_tty(),
        stdout_tty: use_color,
        terminal: tty::terminal_size_stdout(),
        auto: auto.as_deref(),
        clipboard: &clipboard::read_clipboard,
    };
    let mut io = menu::Io {
        out: &mut out,
        reader: &mut reader,
    };
    let mut download =
        |s: &mut Obj, url: &str, io: &mut menu::Io, mode: menu::DownloadMode| -> i32 {
            let mut probe = probe_closure(&memo);
            let mut which = which_closure(&which_memo);
            let mut ctx = exec::DownloadCtx {
                root: world.root,
                is_windows: world.is_windows,
                use_color: world.use_color,
                stdin_tty: world.stdin_tty,
                sink: shared.sink(),
                out: io.out,
                reader: io.reader,
                auto: world.auto,
                probe: &mut probe,
                which: &mut which,
            };
            let mut rt = exec::RunRt::real();
            match mode {
                menu::DownloadMode::Full => exec::do_download(s, url, &mut ctx, &mut rt),
                menu::DownloadMode::Summary => exec::do_summary(s, url, &mut ctx, &mut rt),
                menu::DownloadMode::AudioOnly | menu::DownloadMode::VideoOnly => {
                    // the one-off modes: the run gets a copy with its type
                    // set, the stored settings are left untouched
                    let kind = if mode == menu::DownloadMode::AudioOnly {
                        "audio only"
                    } else {
                        "video no audio"
                    };
                    let mut one = (*s).clone();
                    config::set(&mut one, "run_mode", Value::Str(kind.to_string()));
                    exec::do_download(&one, url, &mut ctx, &mut rt)
                }
            }
        };
    // FR-13's trigger rule: the check lives at exactly one call site, the
    // top of the menu, tty only, once a day. `--update` and item 12 are
    // the forced forms and run no check of their own.
    let mut updater = UpdWorld::new(root, is_windows, use_color, &shared);
    updater.cache = std::rc::Rc::clone(&memo);
    updater.which_memo = std::rc::Rc::clone(&which_memo);
    let mut update =
        |s: &mut Obj, io: &mut menu::Io| match updater_run(s, UpdMode::All, updater.clone(), io) {
            Ok(_) => Ok(()),
            Err(UpdErr::Eof) => Err(MenuErr::Eof),
            Err(UpdErr::Interrupted) => Err(MenuErr::Interrupted),
        };
    let mut quiet_check = |s: &mut Obj, io: &mut menu::Io| match updater_run(
        s,
        UpdMode::Check,
        updater.clone(),
        io,
    ) {
        Ok(_) => Ok(()),
        Err(UpdErr::Eof) => Err(MenuErr::Eof),
        Err(UpdErr::Interrupted) => Err(MenuErr::Interrupted),
    };

    match menu::main_menu(
        &mut settings,
        &mut io,
        &world,
        &mut download,
        &mut update,
        &mut quiet_check,
    ) {
        Ok(code) => Ok(ExitCode::from(code as u8)),
        // python's uncaught path for a read that returns EOF or Ctrl+C
        // inside a submenu: exit 1 (the traceback text is not ported,
        // recorded deviation)
        Err(MenuErr::Eof) => Ok(exit_one("input ended inside a submenu")),
        Err(MenuErr::Interrupted) => Ok(exit_one("cancelled")),
        // GoBack cannot escape main_menu (its dispatch loop repaints on
        // it); the arm stays for exhaustiveness
        Err(MenuErr::GoBack) => Ok(exit_one("escape escaped")),
        Err(MenuErr::Shape(shape)) => Ok(exit_one(&format!(
            "settings value refused with python shape {}",
            shape.token()
        ))),
        Err(MenuErr::Io(msg)) => Ok(exit_one(&format!("could not save settings: {msg}"))),
    }
}

/// The `auto_outdir` memo answer for the quick path (the menu path keeps
/// its own OutdirCache).
fn exit_one(message: &str) -> ExitCode {
    tty::write_stderr(&format!("ytsumrizer: {message}\n"));
    ExitCode::from(1)
}

/// The two `_win_shell_folder` answers; empty everywhere else.
fn shell_folders(env: &resolve::EnvMap) -> (Option<String>, Option<String>) {
    #[cfg(windows)]
    {
        resolve::shell_folder_values(env)
    }
    #[cfg(not(windows))]
    {
        let _ = env;
        (None, None)
    }
}

/// `print()` of one text block to stdout: python's text-mode newline
/// translation and console handling live in the production sink.
fn print_stdout(text: &str) -> Result<(), String> {
    let mut out = tty::StdoutOut::new();
    out.write(text);
    out.flush();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn scratch_dir(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ytsumrizer-gate-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    fn shim(dir: &std::path::Path, name: &str, script: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_string_lossy().into_owned()
    }

    /// Serialized: while one gate test has a shim open for writing, a
    /// sibling thread's forked spawn child inherits that write fd, and
    /// the sibling's own shim spawn then answers ETXTBSY (Text file
    /// busy) until the forked child execs and drops it.
    static GATE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// P12: a staged binary sleeping past a shortened deadline is
    /// killed with its tree and answers failure (-1), promptly.
    #[cfg(unix)]
    #[test]
    fn a_sleeping_gate_binary_is_killed_and_answers_failure() {
        let _gate = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch_dir("sleep");
        let pidfile = dir.join("gate.pid");
        let script = format!(
            "#!/bin/sh\necho $$ > \"{}\"\nsleep 30\n",
            pidfile.to_string_lossy()
        );
        let binary = shim(&dir, "sleeper", &script);
        let started = std::time::Instant::now();
        let rc = status_bounded(
            &binary,
            &["--selftest".to_string()],
            std::time::Duration::from_millis(100),
        );
        assert_eq!(rc, -1, "a timeout never answers success");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "the deadline, not the sleeper, ended the wait"
        );
        let pid_text = std::fs::read_to_string(&pidfile).expect("the shim wrote its pid");
        let pid: i32 = pid_text.trim().parse().expect("pid");
        let mut dead = false;
        for _ in 0..40 {
            if unsafe { libc::kill(pid, 0) } != 0 {
                dead = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(dead, "gate child {pid} survived the deadline kill");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// P12: a binary exiting inside the deadline passes its code
    /// through like the old `.status()` gate did.
    #[cfg(unix)]
    #[test]
    fn a_finished_gate_binary_passes_its_exit_code_through() {
        let _gate = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch_dir("finish");
        let ok = shim(&dir, "okgate", "#!/bin/sh\nexit 0\n");
        let bad = shim(&dir, "badgate", "#!/bin/sh\nexit 3\n");
        let timeout = std::time::Duration::from_secs(10);
        assert_eq!(status_bounded(&ok, &["--selftest".to_string()], timeout), 0);
        assert_eq!(
            status_bounded(&bad, &["--selftest".to_string()], timeout),
            3
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_gate_binary_answers_failure() {
        let _gate = GATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            status_bounded(
                "ytsumrizer-no-such-gate-binary",
                &["--selftest".to_string()],
                std::time::Duration::from_secs(5),
            ),
            -1
        );
    }

    /// P59: a which miss is not memoised - the next lookup resolves
    /// again (a binary installed mid-session is found), while a hit
    /// is stored and answers from the map.
    #[test]
    fn a_which_miss_is_not_memoised_but_a_hit_is() {
        let hits = std::cell::RefCell::new(WhichHits::new());
        let calls = std::cell::Cell::new(0);
        let miss = memoized_which(&hits, "tool", |_| {
            calls.set(calls.get() + 1);
            None
        });
        assert_eq!(miss, None);
        let hit = memoized_which(&hits, "tool", |_| {
            calls.set(calls.get() + 1);
            Some("/bin/tool".to_string())
        });
        assert_eq!(hit.as_deref(), Some("/bin/tool"));
        let cached = memoized_which(&hits, "tool", |_| {
            calls.set(calls.get() + 1);
            Some("/elsewhere/tool".to_string())
        });
        assert_eq!(cached.as_deref(), Some("/bin/tool"));
        assert_eq!(calls.get(), 2, "the miss re-resolved, the hit did not");
    }
}
