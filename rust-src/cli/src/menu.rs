//! The interactive menu (specsheet section 4, phase-6 port notes):
//! pick_list, ask_bool, the batch list, run_batch, multi_url, the
//! folder dialog, act and the main loop. Everything here is driven
//! through the tty seams, so the whole menu runs in tests and in the
//! differential harness without a terminal.
//!
//! Port rules recorded in the phase-6 notes: items 2-11, 13 and 14 are
//! wired in full; the batch downloads (item 1), the item 12 updaters and
//! the URL quick modes (0 full, s summary, a audio only, v video only)
//! are the caller's jobs (phase 7/8) and arrive here as typed refusals or
//! injected closures. "keep
//! current" answers return None instead of python's raw-value
//! round-trip: a loaded settings object always carries every key, so
//! the two are indistinguishable in every reachable state.

use crate::args::{TEMPLATE_DEFAULT, clean_url, parse_lang_input, split_urls};
use crate::config::{self, AUDIO_FORMATS, CONTAINERS, Obj, RESOLUTIONS, SRT_MODES, Value};
use crate::resolve::{self, ShapeKind};
use crate::term::{A_AMBER, A_DARKGREY, A_GREY, CLEAR, c};
use crate::tty::{self, Out, ReadOutcome, Reader};
use crate::ui::{self, WIDTH};

/// Everything the menu reads from its process world (python reads these
/// from module globals, os.name, the filesystem and the console).
pub struct World<'a> {
    pub version: &'a str,
    pub root: &'a str,
    pub config_path: &'a str,
    pub is_windows: bool,
    pub use_color: bool,
    pub stdin_tty: bool,
    pub stdout_tty: bool,
    pub terminal: Option<(i64, i64)>,
    /// the auto_outdir() answer (memoized in the real glue, audit F6)
    pub auto: Option<&'a str>,
    /// the system-clipboard read (FR-17): a seam so tests script it
    pub clipboard: &'a dyn Fn() -> Option<String>,
}

/// The two seams for one menu session.
pub struct Io<'a> {
    pub out: &'a mut dyn Out,
    pub reader: &'a mut dyn Reader,
}

#[derive(Debug)]
pub enum MenuErr {
    GoBack,
    Eof,
    Interrupted,
    Shape(ShapeKind),
    Io(String),
}

impl From<ShapeKind> for MenuErr {
    fn from(shape: ShapeKind) -> Self {
        MenuErr::Shape(shape)
    }
}

/// One menu pick's answer: repaint or leave the loop.
pub enum ActOutcome {
    Repaint(bool),
    Exit,
}

/// The downloader seam's modes: the full media run, the summary grab
/// (subtitles to text first, sound only when that fails), and the two
/// one-off modes the `a` and `v` keys ask for, which run a copy of the
/// settings with the type overridden and never rewrite the stored one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DownloadMode {
    Full,
    Summary,
    AudioOnly,
    VideoOnly,
}

impl DownloadMode {
    /// The words the batch screen uses for the mode the user picked.
    pub fn label(self) -> &'static str {
        match self {
            DownloadMode::Full => "video with sound",
            DownloadMode::Summary => "stripped summary",
            DownloadMode::AudioOnly => "audio only",
            DownloadMode::VideoOnly => "video only",
        }
    }
}

/// The injected downloader: settings, url, io, mode.
pub type DownloadFn<'a> = dyn FnMut(&mut Obj, &str, &mut Io, DownloadMode) -> i32 + 'a;

fn read(io: &mut Io, prompt: &str, below: Option<&[String]>) -> ReadOutcome {
    io.reader.read_line(prompt, below, io.out)
}

/// The main prompt's read (FR-17): on a real tty a bare "0" acts on the
/// keypress; every other call site keeps the plain line contract.
fn read_quick0(io: &mut Io, prompt: &str, below: Option<&[String]>) -> ReadOutcome {
    io.reader.read_line_quick0(prompt, below, io.out)
}

/// python `print(...)`: the line plus its newline, flushed (the extra
/// flush is unobservable in bytes; python's print flushes a tty line
/// buffer the same way).
fn print_line(io: &mut Io, text: &str) {
    io.out.write(text);
    io.out.write("\n");
    io.out.flush();
}

fn print_lines(io: &mut Io, lines: &[String]) {
    for line in lines {
        io.out.write(line);
        io.out.write("\n");
    }
    io.out.flush();
}

/// python `%s` of a possibly missing value ("None" for a missing key).
fn value_text(value: Option<&Value>) -> String {
    match value {
        Some(v) => config::py_str(v),
        None => "None".to_string(),
    }
}

fn outdir_of(s: &Obj, world: &World) -> Result<String, MenuErr> {
    Ok(resolve::resolve_outdir(s, world.auto, world.root)?)
}

fn save(s: &Obj, world: &World) -> Result<(), MenuErr> {
    config::save_settings(std::path::Path::new(world.config_path), s)
        .map_err(|e| MenuErr::Io(e.to_string()))
}

/// A refused save as a warning message, never a menu exit (P42): the
/// startup save and the loop saves retry on the next change, so a file
/// that cannot be written yet (an invalid-UTF-8 settings file included)
/// warns once per attempt and the menu stays open on the in-memory
/// settings. The quit path keeps `save`'s refusal fatal: it is the last
/// write of the session and its bye line claims the settings saved.
fn save_warning(s: &Obj, world: &World) -> Option<String> {
    match save(s, world) {
        Ok(()) => None,
        Err(MenuErr::Io(msg)) => Some(msg),
        Err(e) => Some(format!("{e:?}")),
    }
}

fn print_save_warning(io: &mut Io, world: &World, msg: &str) {
    print_line(
        io,
        &c(
            world.use_color,
            A_AMBER,
            &format!(
                "  could not save settings: {msg} - changes will not persist until the file can be written"
            ),
        ),
    );
}

fn read_line_or(io: &mut Io, prompt: &str, below: Option<&[String]>) -> Result<String, MenuErr> {
    match read(io, prompt, below) {
        ReadOutcome::Line(line) => Ok(line),
        ReadOutcome::Escape => Err(MenuErr::GoBack),
        ReadOutcome::Eof => Err(MenuErr::Eof),
        ReadOutcome::Interrupted => Err(MenuErr::Interrupted),
    }
}

/// A hold with the same typed contract: enter proceeds, escape backs
/// out and EOF or Ctrl+C propagate, exactly as at a menu read (P44).
fn hold_or(io: &mut Io) -> Result<(), MenuErr> {
    match tty::hold(io.out, io.reader) {
        ReadOutcome::Line(_) => Ok(()),
        ReadOutcome::Escape => Err(MenuErr::GoBack),
        ReadOutcome::Eof => Err(MenuErr::Eof),
        ReadOutcome::Interrupted => Err(MenuErr::Interrupted),
    }
}

/// The menu and its hint block: the screen every download flow starts
/// from, repainted above each url.
fn paint_menu(s: &Obj, io: &mut Io, world: &World) -> Result<(), MenuErr> {
    if world.use_color {
        io.out.write(CLEAR);
        io.out.flush();
    }
    let outdir = outdir_of(s, world)?;
    print_lines(
        io,
        &ui::render_lines(world.version, s, &outdir, world.is_windows, world.use_color)?,
    );
    print_lines(io, &ui::hint_lines(&outdir, world.use_color));
    Ok(())
}

/// The clipboard key rows (FR-17, FR-22, FR-23): every link the
/// clipboard carries, space or comma separated, painted with the menu and
/// its hint block, then the grab in the asked mode. A list repaints the
/// menu before each link, the same run screen item 1 shows, so finished
/// runs cannot stack up and scroll the screen away. No link prints the
/// amber line and holds; the summary mode says what it is about to do.
/// Escape during a run stops that run and the rest of the list.
fn clipboard_grab(
    s: &mut Obj,
    io: &mut Io,
    world: &World,
    download: &mut DownloadFn<'_>,
    mode: DownloadMode,
) -> Result<ActOutcome, MenuErr> {
    let urls = (world.clipboard)()
        .map(|text| split_urls(&text))
        .unwrap_or_default();
    if urls.is_empty() {
        print_line(
            io,
            &c(world.use_color, A_AMBER, "  no link on the clipboard"),
        );
        hold_or(io)?;
        return Ok(ActOutcome::Repaint(true));
    }
    paint_menu(s, io, world)?;
    let total = urls.len();
    for (i, url) in urls.iter().enumerate() {
        if i > 0 && total > 1 {
            paint_menu(s, io, world)?;
        }
        if mode == DownloadMode::Summary {
            print_line(
                io,
                &c(
                    world.use_color,
                    A_AMBER,
                    "  summary: subtitles to text first",
                ),
            );
        }
        if total > 1 {
            print_line(io, &ui::url_head(i, total, url, world.use_color));
        }
        let rc = download(s, url, io, mode);
        // 130 is escape; -1 is the Ctrl+C cancel of this item. Either one
        // ends the list instead of starting the next link
        if rc == 130 || rc == -1 {
            break;
        }
    }
    Ok(ActOutcome::Repaint(false))
}

// ------------------------------------------------------------- submenus

/// `pick_list`: a numbered choice block, escape backs out. Some(value)
/// stores the picked option; None keeps the current value.
pub fn pick_list(
    title: &str,
    options: &[&str],
    current: Option<&Value>,
    io: &mut Io,
    world: &World,
) -> Result<Option<Value>, MenuErr> {
    print_line(io, &format!("  {title}"));
    let current_text = value_text(current);
    for (i, option) in options.iter().enumerate() {
        let row = ui::pick_row(option, &current_text, (i + 1) as i64, world.use_color);
        print_line(io, &row);
    }
    let prompt = format!("  number (enter = keep {current_text}): ");
    let raw = read_line_or(io, &prompt, None)?;
    let raw = raw.trim().to_string();
    if raw.is_empty() {
        return Ok(None);
    }
    match config::py_int(&raw) {
        None => {
            print_line(io, "  invalid number");
            hold_or(io)?;
            Ok(None)
        }
        Some(idx) if idx >= 1 && idx <= options.len() as i64 => {
            Ok(Some(Value::Str(options[(idx - 1) as usize].to_string())))
        }
        Some(_) => {
            print_line(io, "  out of range");
            hold_or(io)?;
            Ok(None)
        }
    }
}

/// `ask_bool`: y/yes/on/1 true, n/no/off/0 false, anything else keeps
/// the current value.
pub fn ask_bool(
    label: &str,
    current: Option<&Value>,
    io: &mut Io,
) -> Result<Option<Value>, MenuErr> {
    let prompt = format!(
        "  {label} (now {}) y/n (enter = keep): ",
        ui::onoff(current)
    );
    let raw = read_line_or(io, &prompt, None)?;
    match raw.trim().to_lowercase().as_str() {
        "y" | "yes" | "on" | "1" => Ok(Some(Value::Bool(true))),
        "n" | "no" | "off" | "0" => Ok(Some(Value::Bool(false))),
        _ => Ok(None),
    }
}

/// `paint_batch`: menu on top, the chosen mode and the input rules under
/// it, the collected list last.
fn paint_batch(
    s: &Obj,
    entries: &[String],
    mode: DownloadMode,
    io: &mut Io,
    world: &World,
) -> Result<(), MenuErr> {
    paint_menu(s, io, world)?;
    print_line(
        io,
        &format!("  mode: {}", c(world.use_color, A_AMBER, mode.label())),
    );
    print_line(
        io,
        &c(
            world.use_color,
            A_AMBER,
            "  urls - spaces or commas separate, empty line starts",
        ),
    );
    print_line(
        io,
        &c(world.use_color, A_DARKGREY, "  escape returns to the menu"),
    );
    for (n, text) in entries.iter().enumerate() {
        print_line(io, &ui::batch_row((n + 1) as i64, text, world.use_color));
    }
    Ok(())
}

/// Item 1 asks for the run's mode before it takes any url: the same four
/// choices the key rows carry, answered as a line. The choices print on
/// two lines so the prompt stays inside the box width. Enter keeps video
/// with sound; escape returns to the menu.
fn batch_mode(io: &mut Io, world: &World) -> Result<DownloadMode, MenuErr> {
    loop {
        print_line(
            io,
            &c(
                world.use_color,
                A_GREY,
                "  download type - 0 video with sound, a audio only,",
            ),
        );
        let raw = match read(io, "  v video only, s summary (enter = 0): ", None) {
            ReadOutcome::Line(line) => line,
            ReadOutcome::Escape => return Err(MenuErr::GoBack),
            ReadOutcome::Eof => return Err(MenuErr::Eof),
            ReadOutcome::Interrupted => return Err(MenuErr::Interrupted),
        };
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "0" => return Ok(DownloadMode::Full),
            "s" => return Ok(DownloadMode::Summary),
            "a" => return Ok(DownloadMode::AudioOnly),
            "v" => return Ok(DownloadMode::VideoOnly),
            _ => print_line(io, &c(world.use_color, A_AMBER, "  choose 0, a, v or s")),
        }
    }
}

/// `run_batch`: the collected entries in order, one at a time, in the
/// chosen mode; a bad entry is marked and skipped, escape (rc 130) stops
/// the batch. Returns True when at least one download started.
pub fn run_batch(
    s: &mut Obj,
    entries: &[String],
    io: &mut Io,
    world: &World,
    download: &mut DownloadFn<'_>,
    mode: DownloadMode,
) -> Result<bool, MenuErr> {
    let total = entries.len();
    let mut started = false;
    for (i, text) in entries.iter().enumerate() {
        paint_menu(s, io, world)?;
        let url = clean_url(Some(text)).filter(|u| !u.is_empty());
        print_line(
            io,
            &match &url {
                Some(u) => ui::url_head(i, total, u, world.use_color),
                None => {
                    c(
                        world.use_color,
                        A_GREY,
                        &format!("  url {} of {}  ", i + 1, total),
                    ) + &c(world.use_color, A_AMBER, "error in url")
                }
            },
        );
        let Some(url) = url else {
            print_line(
                io,
                &format!(
                    "  {} not a url - skipped",
                    c(world.use_color, A_AMBER, "...")
                ),
            );
            continue;
        };
        let rc = download(s, &url, io, mode);
        if rc == 130 || rc == -1 {
            break;
        }
        started = true;
    }
    Ok(started)
}

/// `multi_url`: pick the mode, then collect urls one per line, an empty
/// line starts the downloads, escape returns to the menu. A line may hold
/// several urls separated by spaces or commas; a line with no url
/// stays in the list marked. Returns True when the main menu must
/// repaint.
pub fn multi_url(
    s: &mut Obj,
    io: &mut Io,
    world: &World,
    download: &mut DownloadFn<'_>,
) -> Result<bool, MenuErr> {
    let mode = batch_mode(io, world)?;
    let mut entries: Vec<String> = Vec::new();
    loop {
        paint_batch(s, &entries, mode, io, world)?;
        let prompt = format!("  url {}: ", entries.len() + 1);
        match read(io, &prompt, None) {
            ReadOutcome::Escape => return Ok(true),
            ReadOutcome::Eof => return Err(MenuErr::Eof),
            ReadOutcome::Interrupted => return Err(MenuErr::Interrupted),
            ReadOutcome::Line(raw) => {
                let text = raw.trim().to_string();
                if text.is_empty() {
                    break;
                }
                let urls = split_urls(&text);
                if urls.is_empty() {
                    entries.push(text);
                } else {
                    entries.extend(urls);
                }
            }
        }
    }
    if entries.is_empty() {
        return Ok(true);
    }
    Ok(!run_batch(s, &entries, io, world, download, mode)?)
}

// ---------------------------------------------------------- folder dialog

/// Native folder picker: a path or None (cancel / not available).
/// Silently None when not attached to a console, so piped and test runs
/// never trigger a GUI. Windows: SHBrowseForFolderW; posix: the
/// zenity/kdialog shell-out (python tries tkinter first - not ported,
/// recorded deviation).
pub fn folder_dialog(initial: &str, world: &World) -> Option<String> {
    if !(world.stdin_tty && world.stdout_tty) {
        return None;
    }
    #[cfg(windows)]
    {
        // python's windows dialog ignores the initial path (BROWSEINFO
        // has no initial-directory field)
        let _ = initial;
        windows_folder_dialog()
    }
    #[cfg(unix)]
    {
        posix_folder_dialog(initial)
    }
}

#[cfg(windows)]
fn windows_folder_dialog() -> Option<String> {
    use windows_sys::Win32::Foundation::{S_FALSE, S_OK};
    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
    };
    // BIF_NEWDIALOGSTYLE dialogs need a COM-initialized thread; a thread
    // owned by another apartment (RPC_E_CHANGED_MODE) still shows the
    // dialog, and only an apartment this call initialized is torn down.
    // The windows-sys const is an i32 where the call takes u32.
    let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    let com_owned = hr == S_OK || hr == S_FALSE;
    let picked = browse_dialog();
    if com_owned {
        unsafe { CoUninitialize() };
    }
    picked
}

#[cfg(windows)]
fn browse_dialog() -> Option<String> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{
        BIF_EDITBOX, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, SHBrowseForFolderW,
        SHGetPathFromIDListW,
    };
    const MAX_PATH_W: usize = 260;
    let title: Vec<u16> = "choose download folder\0".encode_utf16().collect();
    let mut display = [0u16; MAX_PATH_W];
    let mut info: BROWSEINFOW = unsafe { std::mem::zeroed() };
    info.pszDisplayName = display.as_mut_ptr();
    info.lpszTitle = title.as_ptr();
    info.ulFlags = BIF_RETURNONLYFSDIRS | BIF_EDITBOX | BIF_NEWDIALOGSTYLE;
    let pidl = unsafe { SHBrowseForFolderW(&info) };
    if pidl.is_null() {
        return None;
    }
    let mut path = [0u16; MAX_PATH_W];
    let ok = unsafe { SHGetPathFromIDListW(pidl, path.as_mut_ptr()) };
    unsafe { CoTaskMemFree(pidl.cast()) };
    if ok == 0 {
        return None;
    }
    let len = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    let picked = String::from_utf16_lossy(&path[..len]);
    if picked.is_empty() {
        None
    } else {
        Some(picked)
    }
}

#[cfg(unix)]
fn posix_folder_dialog(initial: &str) -> Option<String> {
    // P06: the dialog child runs under a 5 s deadline, killed on
    // expiry, exactly as the clipboard grab does; a timeout answers
    // None for that attempt, as a spawn failure did.
    const HELPER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
    let attempts: [(&str, &[&str]); 2] = [
        ("zenity", &["--file-selection", "--directory"]),
        ("kdialog", &["--getexistingdirectory"]),
    ];
    for (program, args) in attempts {
        if resolve::which_from_process(program).is_none() {
            continue;
        }
        let mut arg_vec: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        if !initial.is_empty() {
            arg_vec.push(initial.to_string());
        }
        let Some((success, stdout)) =
            crate::exec::output_bounded_real(program, &arg_vec, HELPER_TIMEOUT)
        else {
            continue;
        };
        if success {
            let picked = stdout.trim().to_string();
            if !picked.is_empty() {
                return Some(picked);
            }
        }
    }
    None
}

// ------------------------------------------------------------------ act

/// `act(choice, s)`: one menu pick. Returns Repaint(needs_repaint),
/// python's bool(act(...)) with the None branches as Repaint(false), or
/// Exit for item 14.
pub fn act(
    choice: &str,
    s: &mut Obj,
    io: &mut Io,
    world: &World,
    download: &mut DownloadFn<'_>,
    update: &mut dyn FnMut(&mut Obj, &mut Io) -> Result<(), MenuErr>,
) -> Result<ActOutcome, MenuErr> {
    let repaint = match choice {
        // FR-17: the clipboard quick-paste - the same screen and result
        // state as a pasted url plus enter
        "0" => return clipboard_grab(s, io, world, download, DownloadMode::Full),
        // FR-22: the summary grab - subtitles to text first, sound only
        // when that fails
        "s" | "S" => return clipboard_grab(s, io, world, download, DownloadMode::Summary),
        // the one-off modes: same clipboard link, the settings untouched
        "a" | "A" => return clipboard_grab(s, io, world, download, DownloadMode::AudioOnly),
        "v" | "V" => return clipboard_grab(s, io, world, download, DownloadMode::VideoOnly),
        // FR-12: the multiple-url list now sits first in the menu
        "1" => return Ok(ActOutcome::Repaint(multi_url(s, io, world, download)?)),
        "2" => {
            let picked = pick_list(
                "container",
                &CONTAINERS,
                config::get(s, "video_container"),
                io,
                world,
            )?;
            if let Some(value) = picked {
                config::set(s, "video_container", value);
            }
            true
        }
        "3" => {
            let picked = pick_list(
                "max height",
                &RESOLUTIONS,
                config::get(s, "video_resolution"),
                io,
                world,
            )?;
            if let Some(value) = picked {
                config::set(s, "video_resolution", value);
            }
            true
        }
        "4" => {
            let picked = pick_list(
                "audio format (needs ffmpeg to convert)",
                &AUDIO_FORMATS,
                config::get(s, "audio_format"),
                io,
                world,
            )?;
            if let Some(value) = picked {
                config::set(s, "audio_format", value);
            }
            true
        }
        "5" => {
            let current = outdir_of(s, world)?;
            if let Some(picked) = folder_dialog(&current, world) {
                config::set(s, "output_dir", Value::Str(picked));
                return Ok(ActOutcome::Repaint(false));
            }
            let prompt = format!("  folder (enter = keep {current}): ");
            let raw = read_line_or(io, &prompt, None)?;
            let raw = raw.trim().trim_matches('"').to_string();
            if !raw.is_empty() {
                config::set(s, "output_dir", Value::Str(raw));
            }
            true
        }
        "6" => {
            print_line(io, "  filename template - standard templates:");
            let current = config::get(s, "filename_template");
            for (i, preset) in TEMPLATE_PRESETS.iter().enumerate() {
                let selected = matches!(current, Some(Value::Str(t)) if t == preset);
                let row = format!(
                    "    {} {:>2}  {}",
                    ui::sel_mark(selected, world.use_color),
                    i + 1,
                    preset
                );
                print_line(io, &row);
            }
            let prompt = format!(
                "  number 1-{}, or type a template (enter = keep): ",
                TEMPLATE_PRESETS.len()
            );
            let raw = read_line_or(io, &prompt, None)?;
            let raw = raw.trim().to_string();
            if !raw.is_empty() {
                // python: raw.isdigit() and 1 <= int(raw) <= len
                let isdigits = raw.chars().all(|ch| ch.is_ascii_digit());
                let slot = if isdigits {
                    raw.parse::<i64>().ok()
                } else {
                    None
                };
                match slot {
                    Some(n) if (1..=TEMPLATE_PRESETS.len() as i64).contains(&n) => {
                        config::set(
                            s,
                            "filename_template",
                            Value::Str(TEMPLATE_PRESETS[(n - 1) as usize].to_string()),
                        );
                    }
                    _ => config::set(s, "filename_template", Value::Str(raw)),
                }
            }
            true
        }
        "7" => {
            let answer = ask_bool("subtitles", config::get(s, "subtitles"), io)?;
            // the toggle commits only once the follow-up completes, so
            // escape at the language prompt discards the whole change,
            // exactly as EOF already did (P40)
            let subtitles = match &answer {
                Some(value) => config::py_truthy(value),
                None => config::get(s, "subtitles").is_some_and(config::py_truthy),
            };
            if subtitles {
                let plain = ui::sub_lang_lines(WIDTH);
                let block: Vec<String> = plain
                    .iter()
                    .map(|line| c(world.use_color, A_DARKGREY, line))
                    .collect();
                let under = tty::block_under_input(
                    &plain,
                    world.use_color,
                    world.stdin_tty,
                    world.terminal,
                );
                if !under {
                    // no room under a live cursor: the block goes above the
                    // input, where it is on screen while the value is typed
                    print_lines(io, &block);
                }
                print_line(io, "  enter languages separated by commas (enter = keep):");
                // python passes the COLORED block as `below` and the plain
                // lines to the room check
                let below = if under { Some(block.as_slice()) } else { None };
                let raw = read_line_or(io, "", below)?;
                if let Some(value) = &answer {
                    config::set(s, "subtitles", value.clone());
                }
                let raw = raw.trim().to_string();
                if !raw.is_empty() {
                    let (kept, bad, unknown) = parse_lang_input(Some(&raw));
                    if !kept.is_empty() {
                        config::set(s, "subtitle_langs", Value::Str(kept.join(",")));
                    }
                    let mut said: Vec<String> = Vec::new();
                    if !bad.is_empty() {
                        said.push(format!("not a language code, dropped: {}", bad.join(", ")));
                    }
                    if !unknown.is_empty() {
                        said.push(format!(
                            "not in the language list, kept: {}",
                            unknown.join(", ")
                        ));
                    }
                    if !bad.is_empty() && kept.is_empty() {
                        said.push(format!(
                            "nothing valid left, kept {}",
                            value_text(config::get(s, "subtitle_langs"))
                        ));
                    }
                    if under && !said.is_empty() {
                        // the input row becomes the verdict and the block is
                        // repainted under it: step back onto the input row,
                        // rewrite it, redraw the block, step back up
                        io.out.write("\x1b[1A\r\x1b[2K");
                        for text in &said {
                            print_line(io, &c(world.use_color, A_AMBER, &format!("  {text}")));
                        }
                        print_lines(io, &block);
                        // every printed line ended with a newline, so the
                        // cursor sits block+said rows below the input row
                        // the first verdict overwrote: step back over the
                        // block and each verdict line (P41)
                        io.out.write(&format!("\x1b[{}A", block.len() + said.len()));
                        io.out.flush();
                        hold_or(io)?;
                    } else {
                        for text in &said {
                            print_line(io, &c(world.use_color, A_AMBER, &format!("  {text}")));
                        }
                        if !under {
                            hold_or(io)?;
                        }
                    }
                }
            } else if let Some(value) = answer {
                config::set(s, "subtitles", value);
            }
            true
        }
        "8" => {
            let answer = ask_bool("srt timecode stripper", config::get(s, "srt_stripper"), io)?;
            // as item 7: both writes wait for the mode pick (P40)
            let stripper_on = match &answer {
                Some(value) => config::py_truthy(value),
                None => config::get(s, "srt_stripper").is_some_and(config::py_truthy),
            };
            let mut picked = None;
            if stripper_on {
                let current =
                    Value::Str(config::srt_mode(config::get(s, "srt_stripper_mode")).to_string());
                picked = pick_list("stripper mode", &SRT_MODES, Some(&current), io, world)?;
            }
            if let Some(value) = answer {
                config::set(s, "srt_stripper", value);
            }
            if let Some(value) = picked {
                config::set(s, "srt_stripper_mode", value);
            }
            true
        }
        "9" => {
            // FR-21: the plain on/off toggle; no follow-up prompt
            let answer = ask_bool("download info field", config::get(s, "info_field"), io)?;
            if let Some(value) = answer {
                config::set(s, "info_field", value);
            }
            true
        }
        "10" => {
            let answer = ask_bool("playlist mode", config::get(s, "playlist"), io)?;
            // as item 7: both writes wait for the max-items answer (P40)
            let playlist = match &answer {
                Some(value) => config::py_truthy(value),
                None => config::get(s, "playlist").is_some_and(config::py_truthy),
            };
            if playlist {
                let prompt = format!(
                    "  max items (0 = all, enter = keep {}): ",
                    value_text(config::get(s, "playlist_max_items"))
                );
                let raw = read_line_or(io, &prompt, None)?;
                if let Some(value) = &answer {
                    config::set(s, "playlist", value.clone());
                }
                let raw = raw.trim().to_string();
                if !raw.is_empty() {
                    match config::py_int(&raw) {
                        Some(n) => config::set(s, "playlist_max_items", Value::Int(n)),
                        None => {
                            print_line(
                                io,
                                &format!(
                                    "  not a number - kept {}",
                                    value_text(config::get(s, "playlist_max_items"))
                                ),
                            );
                            hold_or(io)?;
                        }
                    }
                }
            } else if let Some(value) = answer {
                config::set(s, "playlist", value);
            }
            true
        }
        "11" => {
            for (key, value) in config::defaults() {
                config::set(s, &key, value);
            }
            print_line(io, "  defaults restored");
            hold_or(io)?;
            true
        }
        "12" => {
            // the updaters run here (phase 8): both halves behind
            // update_all, then python's "press enter to go back" hold
            update(s, io)?;
            match read(io, "  press enter to go back: ", None) {
                ReadOutcome::Line(_) | ReadOutcome::Escape => {}
                ReadOutcome::Eof => return Err(MenuErr::Eof),
                ReadOutcome::Interrupted => return Err(MenuErr::Interrupted),
            }
            true
        }
        "13" => {
            let new_value = !config::get(s, "auto_update").is_some_and(config::py_truthy);
            config::set(s, "auto_update", Value::Bool(new_value));
            // no save here (audit F8): main_menu saves after act returns,
            // so every action has exactly one save site
            // owner call 2026-10-17i: the off notice says what off means
            let tail = if new_value {
                "checked once a day at start"
            } else {
                "no startup check"
            };
            print_line(
                io,
                &format!(
                    "  auto update {} - {tail}",
                    ui::onoff(Some(&Value::Bool(new_value)))
                ),
            );
            hold_or(io)?;
            true
        }
        "14" | "q" | "quit" | "exit" => {
            save(s, world)?;
            print_line(io, &format!("bye. defaults saved to {}", world.config_path));
            return Ok(ActOutcome::Exit);
        }
        _ => {
            if !choice.is_empty() {
                print_line(io, "  pick 1-14 or paste a url");
            }
            true
        }
    };
    Ok(ActOutcome::Repaint(repaint))
}

// ------------------------------------------------------------- main loop

/// `main_menu`: the loop the whole interactive product runs in.
/// `download` is the phase-7 downloader (a typed refusal until then);
/// `update` is the phase-8 updater pair item 12 runs; `quiet_check` is
/// the startup auto-update check - python's `auto_update_check(s)` at
/// the one call site FR-13 pins, which now really fetches.
pub fn main_menu(
    s: &mut Obj,
    io: &mut Io,
    world: &World,
    download: &mut DownloadFn<'_>,
    update: &mut dyn FnMut(&mut Obj, &mut Io) -> Result<(), MenuErr>,
    quiet_check: &mut dyn FnMut(&mut Obj, &mut Io) -> Result<(), MenuErr>,
) -> Result<i32, MenuErr> {
    tty::enable_vt_output();
    let mut dirty = true;
    let mut results = false;
    let mut started = false;
    let mut pending_save_warning: Option<String> = None;
    loop {
        if dirty {
            if world.use_color {
                io.out.write(CLEAR);
                io.out.flush();
            }
            let outdir = outdir_of(s, world)?;
            print_lines(
                io,
                &ui::render_lines(world.version, s, &outdir, world.is_windows, world.use_color)?,
            );
            print_lines(io, &ui::hint_lines(&outdir, world.use_color));
            dirty = false;
            results = false;
        }
        if !started {
            // after the first paint, so the notice is not wiped by the clear
            started = true;
            quiet_check(s, io)?;
            // a refused startup save warns below instead of exiting
            // before the first prompt (P42)
            pending_save_warning = save_warning(s, world);
        }
        if let Some(msg) = pending_save_warning.take() {
            print_save_warning(io, world, &msg);
        }
        match read_quick0(io, "> ", None) {
            ReadOutcome::Eof | ReadOutcome::Interrupted => {
                io.out.write("\n");
                io.out.flush();
                return Ok(0);
            }
            ReadOutcome::Escape => {
                // escape: wipe the results if any are on screen, else no-op
                if results {
                    dirty = true;
                }
            }
            ReadOutcome::Line(line) => {
                let choice = line.trim().to_string();
                if let Some(url) = clean_url(Some(&choice)).filter(|u| !u.is_empty()) {
                    // a new url starts from a fresh menu on top, results below
                    if world.use_color {
                        io.out.write(CLEAR);
                        io.out.flush();
                    }
                    let outdir = outdir_of(s, world)?;
                    print_lines(
                        io,
                        &ui::render_lines(
                            world.version,
                            s,
                            &outdir,
                            world.is_windows,
                            world.use_color,
                        )?,
                    );
                    print_lines(io, &ui::hint_lines(&outdir, world.use_color));
                    download(s, &url, io, DownloadMode::Full);
                    results = true;
                    pending_save_warning = save_warning(s, world);
                    continue;
                }
                let repaint = match act(&choice, s, io, world, download, update) {
                    Ok(ActOutcome::Repaint(repaint)) => repaint,
                    Ok(ActOutcome::Exit) => return Ok(0),
                    Err(MenuErr::GoBack) => true,
                    Err(other) => return Err(other),
                };
                // item 1 answers false when downloads ran: the screen then
                // already holds the menu with the last result lines under it
                dirty = repaint;
                results = !dirty;
                // printed after the next paint, so the repaint's clear
                // cannot wipe the refusal before it is read (P42)
                pending_save_warning = save_warning(s, world);
            }
        }
    }
}

/// The four shipped filename templates (python TEMPLATE_PRESETS).
pub const TEMPLATE_PRESETS: [&str; 4] = [
    TEMPLATE_DEFAULT,
    "%(title)s %(upload_date)s",
    "%(title)s %(timestamp>%Y-%m-%d %H-%M)s",
    "%(title)s %(id)s",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tty::{RecEvent, RecordingOut, ScriptItem, ScriptedReader};

    struct TempConfig {
        dir: std::path::PathBuf,
    }

    impl TempConfig {
        fn new() -> Self {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static N: AtomicUsize = AtomicUsize::new(0);
            let n = N.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir()
                .join(format!("ytsumrizer-menu-test-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("temp dir");
            Self { dir }
        }

        fn config_path(&self) -> String {
            self.dir
                .join("settings.json")
                .to_string_lossy()
                .into_owned()
        }

        fn read(&self) -> String {
            std::fs::read_to_string(self.config_path()).unwrap_or_default()
        }
    }

    impl Drop for TempConfig {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn no_link() -> Option<String> {
        None
    }

    fn world<'a>(
        config_path: &'a str,
        version: &'a str,
        use_color: bool,
        stdin_tty: bool,
        terminal: Option<(i64, i64)>,
    ) -> World<'a> {
        world_clip(
            config_path,
            version,
            use_color,
            stdin_tty,
            terminal,
            &no_link,
        )
    }

    fn world_clip<'a>(
        config_path: &'a str,
        version: &'a str,
        use_color: bool,
        stdin_tty: bool,
        terminal: Option<(i64, i64)>,
        clipboard: &'a dyn Fn() -> Option<String>,
    ) -> World<'a> {
        World {
            version,
            root: "",
            config_path,
            is_windows: false,
            use_color,
            stdin_tty,
            stdout_tty: use_color,
            terminal,
            auto: None,
            clipboard,
        }
    }

    fn mega(choice: &str, replies: Vec<ScriptItem>, settings: &mut Obj) -> (String, Vec<String>) {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        std::fs::write(&path, config::render_settings_file(settings)).expect("seed");
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(replies);
        let mut download =
            |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world(&path, "1.5.0", false, false, None);
        let outcome = {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act(choice, settings, &mut io, &w, &mut download, &mut update)
        };
        assert!(
            outcome.is_ok(),
            "act({choice}) failed: {outcome:?}",
            outcome = outcome.err()
        );
        (rec.text(), reader.prompts)
    }

    /// Every interactive write lands flushed before the next logical
    /// write (G6's "no frame sits in a buffer" pin, menu side): for a
    /// pick_list flow the writes group as title + two rows, each group
    /// closed by a flush, and nothing dangles after the last flush.
    #[test]
    fn interactive_writes_flush() {
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![ScriptItem::Line("2".to_string())]);
        let current = Value::Str("a".to_string());
        let w = world("", "1.5.0", false, false, None);
        {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            pick_list("t", &["a", "b"], Some(&current), &mut io, &w).unwrap();
        }
        let events = rec.events();
        assert!(matches!(events.last(), Some(RecEvent::Flush)), "{events:?}");
        assert_eq!(rec.flush_count(), 3, "title + two rows: one flush each");
        for (i, event) in events.iter().enumerate() {
            if let RecEvent::Flush = event {
                assert!(
                    matches!(events.get(i + 1), None | Some(RecEvent::Write(_))),
                    "a flush must close a write group: {events:?}"
                );
            }
        }
    }

    #[test]
    fn pick_list_flows_and_holds() {
        let current = Value::Str("a".to_string());
        let run = |replies: Vec<ScriptItem>| {
            let mut rec = RecordingOut::default();
            let mut reader = ScriptedReader::new(replies);
            let w = world("", "1.5.0", false, false, None);
            let result = {
                let mut io = Io {
                    out: &mut rec,
                    reader: &mut reader,
                };
                pick_list("t", &["a", "b"], Some(&current), &mut io, &w)
            };
            (rec.text(), reader.prompts.clone(), result)
        };

        let (text, prompts, result) = run(vec![ScriptItem::Line("2".to_string())]);
        assert_eq!(result.unwrap(), Some(Value::Str("b".to_string())));
        assert_eq!(prompts.len(), 1);
        assert_eq!(prompts[0], "  number (enter = keep a): ");
        assert!(text.contains("    [x]  1  a"), "{text}");
        assert!(text.contains("    [ ]  2  b"), "{text}");

        let (text, prompts, result) = run(vec![
            ScriptItem::Line("abc".to_string()),
            ScriptItem::Line(String::new()),
        ]);
        assert_eq!(result.unwrap(), None);
        assert_eq!(prompts, vec!["  number (enter = keep a): ", ""]);
        assert!(text.contains("  invalid number"));

        let (text, prompts, result) = run(vec![
            ScriptItem::Line("9".to_string()),
            ScriptItem::Line(String::new()),
        ]);
        assert_eq!(result.unwrap(), None);
        assert_eq!(prompts.len(), 2);
        assert!(text.contains("  out of range"));

        let (_, prompts, result) = run(vec![ScriptItem::Line(String::new())]);
        assert_eq!(result.unwrap(), None, "empty keeps the current value");
        assert_eq!(prompts.len(), 1, "keep does not hold");

        let (_, _, result) = run(vec![ScriptItem::Escape]);
        assert!(matches!(result, Err(MenuErr::GoBack)));
        let (_, _, result) = run(vec![ScriptItem::Eof]);
        assert!(matches!(result, Err(MenuErr::Eof)));
        let (_, _, result) = run(vec![ScriptItem::Interrupted]);
        assert!(matches!(result, Err(MenuErr::Interrupted)));
    }

    /// P44: escape, EOF and Ctrl+C at the hold after a refusal
    /// propagate exactly as they do at the pick prompt itself; only an
    /// answered line proceeds.
    #[test]
    fn hold_outcomes_propagate_like_the_main_read() {
        let run = |replies: Vec<ScriptItem>| {
            let mut rec = RecordingOut::default();
            let mut reader = ScriptedReader::new(replies);
            let current = Value::Str("a".to_string());
            let w = world("", "1.5.0", false, false, None);
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            pick_list("t", &["a", "b"], Some(&current), &mut io, &w)
        };
        let held = |second: ScriptItem| run(vec![ScriptItem::Line("abc".to_string()), second]);
        assert!(
            matches!(held(ScriptItem::Escape), Err(MenuErr::GoBack)),
            "escape at the hold backs out"
        );
        assert!(
            matches!(held(ScriptItem::Eof), Err(MenuErr::Eof)),
            "EOF at the hold propagates"
        );
        assert!(
            matches!(held(ScriptItem::Interrupted), Err(MenuErr::Interrupted)),
            "Ctrl+C at the hold propagates"
        );
        assert_eq!(
            held(ScriptItem::Line(String::new())).unwrap(),
            None,
            "enter at the hold proceeds"
        );
    }

    #[test]
    fn ask_bool_answers() {
        let run = |reply: &str| {
            let mut rec = RecordingOut::default();
            let mut reader = ScriptedReader::new(vec![ScriptItem::Line(reply.to_string())]);
            let current = Value::Bool(true);
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            ask_bool("subtitles", Some(&current), &mut io).unwrap()
        };
        assert_eq!(run("y"), Some(Value::Bool(true)));
        assert_eq!(run("yes"), Some(Value::Bool(true)));
        assert_eq!(run("off"), Some(Value::Bool(false)));
        assert_eq!(run("0"), Some(Value::Bool(false)));
        assert_eq!(run("maybe"), None, "anything else keeps the current value");
        assert_eq!(run(""), None);
    }

    /// Audit F8-style save discipline: item 13 changes the value but
    /// saves nothing; the quit path saves; main_menu saves after act.
    #[test]
    fn save_points() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let seeded = tmp.read();

        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![ScriptItem::Line(String::new())]);
        let mut download =
            |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world(&path, "1.5.0", false, false, None);
        {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            let outcome = act("13", &mut s, &mut io, &w, &mut download, &mut update).unwrap();
            assert!(matches!(outcome, ActOutcome::Repaint(true)));
        }
        assert_eq!(config::get(&s, "auto_update"), Some(&Value::Bool(false)));
        assert_eq!(tmp.read(), seeded, "item 13 must not save");

        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![
            ScriptItem::Line("13".to_string()),
            ScriptItem::Line(String::new()),
            ScriptItem::Line("14".to_string()),
        ]);
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let mut quiet = |_s: &mut Obj, _io: &mut Io| Ok(());
        {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            let code =
                main_menu(&mut s, &mut io, &w, &mut download, &mut update, &mut quiet).unwrap();
            assert_eq!(code, 0);
        }
        assert!(
            tmp.read().contains("\"auto_update\": false"),
            "quit saves the toggled value: {}",
            tmp.read()
        );
    }

    /// P42: an invalid-UTF-8 settings file refuses every save, yet the
    /// menu opens on the loaded-or-default settings with the refusal
    /// warned once at startup; a later toggle retries the save, warns
    /// again on screen and stays in memory, and the retry lands once
    /// the file can be written again.
    #[test]
    fn startup_save_refusal_warns_and_the_menu_stays_open() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let seed: &[u8] = b"\xff\xfe not utf-8";
        let run = |replies: Vec<ScriptItem>| {
            std::fs::write(&path, seed).expect("seed");
            let mut s = config::defaults();
            let mut rec = RecordingOut::default();
            let mut reader = ScriptedReader::new(replies);
            let mut download =
                |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
            let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
            let mut quiet = |_s: &mut Obj, _io: &mut Io| Ok(());
            let w = world(&path, "1.5.0", false, false, None);
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            let code =
                main_menu(&mut s, &mut io, &w, &mut download, &mut update, &mut quiet).unwrap();
            (code, s, rec.text())
        };

        // startup only: the menu opens, warns once, EOF exits clean
        let (code, _s, text) = run(vec![ScriptItem::Eof]);
        assert_eq!(code, 0);
        assert!(text.contains("ytsumrizer  v1.5.0"), "menu painted: {text}");
        assert_eq!(
            text.matches("could not save settings:").count(),
            1,
            "{text}"
        );
        assert!(text.contains("settings file is not valid UTF-8"), "{text}");
        assert_eq!(std::fs::read(&path).unwrap(), seed);

        // a toggle retries the save, warns again after the repaint and
        // holds the new value in memory; EOF at the prompt still exits 0
        let (code, s, text) = run(vec![
            ScriptItem::Line("9".to_string()),
            ScriptItem::Line("y".to_string()),
            ScriptItem::Eof,
        ]);
        assert_eq!(code, 0);
        assert_eq!(
            text.matches("could not save settings:").count(),
            2,
            "{text}"
        );
        assert_eq!(
            config::get(&s, "info_field"),
            Some(&Value::Bool(true)),
            "the toggle landed in memory"
        );
        assert_eq!(std::fs::read(&path).unwrap(), seed, "the file is untouched");

        // the retry itself: once the file is writable again the same
        // save path lands the in-memory settings
        let w = world(&path, "1.5.0", false, false, None);
        assert!(
            save_warning(&s, &w).is_some(),
            "still refused on the bad file"
        );
        std::fs::write(&path, config::render_settings_file(&s)).expect("repair");
        let mut changed = s.clone();
        config::set(&mut changed, "info_field", Value::Bool(false));
        assert_eq!(save_warning(&changed, &w), None, "the retry saves");
        assert!(
            tmp.read().contains("\"info_field\": false"),
            "the retried save landed: {}",
            tmp.read()
        );
    }

    /// The hold rule per site: a refusal or notice followed by an
    /// unlabelled read, so the menu repaint cannot eat the message.
    #[test]
    fn hold_sites() {
        // item 10 with a non-numeric max
        let mut s = config::defaults();
        config::set(&mut s, "playlist", Value::Bool(true));
        let (text, prompts) = mega(
            "10",
            vec![
                ScriptItem::Line("y".to_string()),
                ScriptItem::Line("abc".to_string()),
                ScriptItem::Line(String::new()),
            ],
            &mut s,
        );
        assert!(text.contains("  not a number - kept 0"), "{text}");
        assert_eq!(prompts.last().unwrap(), "", "item 10 holds");

        // item 11's notice
        let mut s = config::defaults();
        config::set(&mut s, "auto_update", Value::Bool(false));
        let (text, prompts) = mega("11", vec![ScriptItem::Line(String::new())], &mut s);
        assert!(text.contains("  defaults restored"));
        assert_eq!(prompts.last().unwrap(), "", "item 11 holds");
        assert_eq!(config::get(&s, "auto_update"), Some(&Value::Bool(true)));

        // item 13's notice
        let mut s = config::defaults();
        let (text, prompts) = mega("13", vec![ScriptItem::Line(String::new())], &mut s);
        assert!(text.contains("  auto update off - no startup check"));
        assert_eq!(prompts.last().unwrap(), "", "item 13 holds");
        let mut s = config::defaults();
        config::set(&mut s, "auto_update", Value::Bool(false));
        let (text, _) = mega("13", vec![ScriptItem::Line(String::new())], &mut s);
        assert!(text.contains("  auto update on - checked once a day at start"));
    }

    /// FR-20: item 8 toggles the stripper and, when on, asks the mode
    /// with the pick list; off answers stop before the mode prompt.
    #[test]
    fn item8_toggles_and_picks_the_mode() {
        let mut s = config::defaults();
        let (text, prompts) = mega(
            "8",
            vec![
                ScriptItem::Line("y".to_string()),
                ScriptItem::Line("3".to_string()),
            ],
            &mut s,
        );
        assert!(text.contains("  stripper mode"), "{text}");
        assert!(text.contains("  3  numbered"), "{text}");
        assert_eq!(
            prompts[0], "  srt timecode stripper (now off) y/n (enter = keep): ",
            "the bool prompt names the item"
        );
        assert_eq!(prompts.len(), 2, "bool prompt then the pick prompt");
        assert_eq!(
            config::get(&s, "srt_stripper"),
            Some(&Value::Bool(true)),
            "y turns the stripper on"
        );
        assert_eq!(
            config::get(&s, "srt_stripper_mode")
                .map(config::py_str)
                .as_deref(),
            Some("numbered"),
            "pick 3 stores the mode"
        );

        let mut s = config::defaults();
        let (text, prompts) = mega("8", vec![ScriptItem::Line("n".to_string())], &mut s);
        assert_eq!(config::get(&s, "srt_stripper"), Some(&Value::Bool(false)));
        assert!(
            config::get(&s, "srt_stripper_mode")
                .map(config::py_str)
                .as_deref()
                == Some("text")
        );
        assert!(!text.contains("  stripper mode"), "off asks no mode");
        assert_eq!(prompts.len(), 1);

        let mut s = config::defaults();
        config::set(&mut s, "srt_stripper", Value::Bool(true));
        let (_, prompts) = mega(
            "8",
            vec![
                ScriptItem::Line(String::new()),
                ScriptItem::Line(String::new()),
            ],
            &mut s,
        );
        assert_eq!(prompts.len(), 2, "keep-current still asks the mode when on");
        assert_eq!(
            config::get(&s, "srt_stripper_mode")
                .map(config::py_str)
                .as_deref(),
            Some("text")
        );
    }

    /// P40: escaping (or EOF at) a follow-up prompt discards the whole
    /// submenu change - the toggle from the first prompt included - so
    /// the save the main loop writes after GoBack holds the prior values.
    #[test]
    fn escape_at_a_follow_up_discards_the_whole_change() {
        let run = |choice: &str, replies: Vec<ScriptItem>, settings: &mut Obj| {
            let tmp = TempConfig::new();
            let path = tmp.config_path();
            let mut rec = RecordingOut::default();
            let mut reader = ScriptedReader::new(replies);
            let mut download =
                |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
            let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
            let w = world(&path, "1.5.0", false, false, None);
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act(choice, settings, &mut io, &w, &mut download, &mut update)
        };

        // item 7: y at the toggle, escape at the language prompt
        let mut s = config::defaults();
        config::set(&mut s, "subtitles", Value::Bool(false));
        config::set(&mut s, "subtitle_langs", Value::Str("en".to_string()));
        let outcome = run(
            "7",
            vec![ScriptItem::Line("y".to_string()), ScriptItem::Escape],
            &mut s,
        );
        assert!(matches!(outcome, Err(MenuErr::GoBack)));
        assert_eq!(config::get(&s, "subtitles"), Some(&Value::Bool(false)));
        assert_eq!(
            config::get(&s, "subtitle_langs"),
            Some(&Value::Str("en".to_string()))
        );

        // item 7 answered: the toggle and the languages land together
        // (the third reply is the hold after the verdict block)
        let mut s = config::defaults();
        config::set(&mut s, "subtitles", Value::Bool(false));
        let outcome = run(
            "7",
            vec![
                ScriptItem::Line("y".to_string()),
                ScriptItem::Line("nl".to_string()),
                ScriptItem::Line(String::new()),
            ],
            &mut s,
        );
        assert!(outcome.is_ok());
        assert_eq!(config::get(&s, "subtitles"), Some(&Value::Bool(true)));
        assert_eq!(
            config::get(&s, "subtitle_langs"),
            Some(&Value::Str("nl".to_string()))
        );

        // item 8: y at the toggle, escape at the mode pick list
        let mut s = config::defaults();
        let outcome = run(
            "8",
            vec![ScriptItem::Line("y".to_string()), ScriptItem::Escape],
            &mut s,
        );
        assert!(matches!(outcome, Err(MenuErr::GoBack)));
        assert_eq!(config::get(&s, "srt_stripper"), Some(&Value::Bool(false)));
        assert_eq!(
            config::get(&s, "srt_stripper_mode"),
            Some(&Value::Str("text".to_string()))
        );

        // item 10: y at the toggle, EOF at the max-items prompt
        let mut s = config::defaults();
        let outcome = run(
            "10",
            vec![ScriptItem::Line("y".to_string()), ScriptItem::Eof],
            &mut s,
        );
        assert!(matches!(outcome, Err(MenuErr::Eof)));
        assert_eq!(config::get(&s, "playlist"), Some(&Value::Bool(false)));
        assert_eq!(config::get(&s, "playlist_max_items"), Some(&Value::Int(0)));

        // ... and through the main loop: escape at item 7's language
        // prompt, then quit - the saved file stays byte-identical
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        config::set(&mut s, "subtitles", Value::Bool(false));
        let seed = config::render_settings_file(&s);
        std::fs::write(&path, &seed).expect("seed");
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![
            ScriptItem::Line("7".to_string()),
            ScriptItem::Line("y".to_string()),
            ScriptItem::Escape,
            ScriptItem::Line("14".to_string()),
        ]);
        let mut download =
            |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let mut quiet = |_s: &mut Obj, _io: &mut Io| Ok(());
        let w = world(&path, "1.5.0", false, false, None);
        let mut io = Io {
            out: &mut rec,
            reader: &mut reader,
        };
        assert_eq!(
            main_menu(&mut s, &mut io, &w, &mut download, &mut update, &mut quiet).unwrap(),
            0
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), seed);
    }

    /// FR-21: item 9 toggles the info field. The plain on/off ask, no
    /// follow-up prompt; y turns it on, n leaves it off, an empty answer
    /// keeps the stored value.
    #[test]
    fn item9_toggles_the_info_field() {
        let mut s = config::defaults();
        let (text, prompts) = mega("9", vec![ScriptItem::Line("y".to_string())], &mut s);
        assert_eq!(config::get(&s, "info_field"), Some(&Value::Bool(true)));
        assert_eq!(
            prompts[0], "  download info field (now off) y/n (enter = keep): ",
            "the bool prompt names the item"
        );
        assert_eq!(prompts.len(), 1, "no follow-up prompt");
        assert!(!text.contains("  pick"), "{text}");

        let mut s = config::defaults();
        let (_, prompts) = mega("9", vec![ScriptItem::Line("n".to_string())], &mut s);
        assert_eq!(config::get(&s, "info_field"), Some(&Value::Bool(false)));
        assert_eq!(prompts.len(), 1);

        let mut s = config::defaults();
        config::set(&mut s, "info_field", Value::Bool(true));
        let (_, prompts) = mega("9", vec![ScriptItem::Line(String::new())], &mut s);
        assert_eq!(config::get(&s, "info_field"), Some(&Value::Bool(true)));
        assert_eq!(prompts.len(), 1, "keep does not hold");
    }

    /// FR-17: zero reads the clipboard seam; a link runs the url path's
    /// screen (Repaint(false) keeps the results on screen), and the paste
    /// is cleaned by clean_url before the download sees it.
    #[test]
    fn item0_pastes_and_starts() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let clip = || Some("watch https://youtu.be/abc, nice".to_string());
        let mut got: Option<String> = None;
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![]);
        let mut download = |_s: &mut Obj, url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 {
            got = Some(url.to_string());
            0
        };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world_clip(&path, "2.0.2", false, false, None, &clip);
        let outcome = {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act("0", &mut s, &mut io, &w, &mut download, &mut update).unwrap()
        };
        assert!(matches!(outcome, ActOutcome::Repaint(false)));
        assert_eq!(got.as_deref(), Some("https://youtu.be/abc"));
        assert!(rec.text().contains("ytsumrizer  v2.0.2"), "menu repainted");
        assert!(reader.prompts.is_empty(), "no extra read");
    }

    /// FR-17: no clipboard (the default world) and a paste without a
    /// link both print one amber line and hold before the repaint.
    #[test]
    fn item0_reports_a_missing_link() {
        let mut s = config::defaults();
        let (text, prompts) = mega("0", vec![ScriptItem::Line(String::new())], &mut s);
        assert!(text.contains("  no link on the clipboard"), "{text}");
        assert_eq!(prompts.last().unwrap(), "", "item 0 holds");

        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let clip = || Some("nothing interesting".to_string());
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![ScriptItem::Line(String::new())]);
        let mut download =
            |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world_clip(&path, "2.0.2", false, false, None, &clip);
        let outcome = {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act("0", &mut s, &mut io, &w, &mut download, &mut update).unwrap()
        };
        assert!(matches!(outcome, ActOutcome::Repaint(true)));
        assert!(rec.text().contains("  no link on the clipboard"));
    }

    /// FR-22: the summary key takes the same clipboard link, repaints the
    /// menu, states the order, and asks the downloader for the summary.
    #[test]
    fn item_s_runs_the_summary_grab() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let clip = || Some("https://youtu.be/abc".to_string());
        let mut got: Option<(String, DownloadMode)> = None;
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![]);
        let mut download = |_s: &mut Obj, url: &str, _io: &mut Io, mode: DownloadMode| -> i32 {
            got = Some((url.to_string(), mode));
            0
        };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world_clip(&path, "2.0.2", false, false, None, &clip);
        let outcome = {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act("s", &mut s, &mut io, &w, &mut download, &mut update).unwrap()
        };
        assert!(matches!(outcome, ActOutcome::Repaint(false)));
        assert_eq!(
            got,
            Some(("https://youtu.be/abc".to_string(), DownloadMode::Summary))
        );
        let text = rec.text();
        assert!(text.contains("ytsumrizer  v2.0.2"), "menu repainted");
        assert!(text.contains("summary: subtitles to text first"), "{text}");
        assert!(reader.prompts.is_empty(), "no extra read");
    }

    /// FR-22: no clipboard link keeps the item 0 answer and holds.
    #[test]
    fn item_s_reports_a_missing_link() {
        let mut s = config::defaults();
        let (text, prompts) = mega("S", vec![ScriptItem::Line(String::new())], &mut s);
        assert!(text.contains("  no link on the clipboard"), "{text}");
        assert_eq!(prompts.last().unwrap(), "", "the summary key holds");
    }

    /// The one-off mode keys: the same clipboard link and repaint, the
    /// downloader asked for the mode, and no mode written to the settings.
    #[test]
    fn item_a_and_v_run_one_off_modes() {
        for (key, want) in [
            ("a", DownloadMode::AudioOnly),
            ("A", DownloadMode::AudioOnly),
            ("v", DownloadMode::VideoOnly),
            ("V", DownloadMode::VideoOnly),
        ] {
            let tmp = TempConfig::new();
            let path = tmp.config_path();
            let mut s = config::defaults();
            std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
            let clip = || Some("https://youtu.be/abc".to_string());
            let mut got: Option<(String, DownloadMode)> = None;
            let mut rec = RecordingOut::default();
            let mut reader = ScriptedReader::new(vec![]);
            let mut download = |_s: &mut Obj, url: &str, _io: &mut Io, mode: DownloadMode| -> i32 {
                got = Some((url.to_string(), mode));
                0
            };
            let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
            let w = world_clip(&path, "2.0.2", false, false, None, &clip);
            let outcome = {
                let mut io = Io {
                    out: &mut rec,
                    reader: &mut reader,
                };
                act(key, &mut s, &mut io, &w, &mut download, &mut update).unwrap()
            };
            assert!(matches!(outcome, ActOutcome::Repaint(false)), "{key}");
            assert_eq!(
                got,
                Some(("https://youtu.be/abc".to_string(), want)),
                "{key}"
            );
            assert!(
                rec.text().contains("ytsumrizer  v2.0.2"),
                "{key}: menu repainted"
            );
            assert_eq!(config::get(&s, "run_mode"), None, "{key}: mode not stored");
            assert!(reader.prompts.is_empty(), "{key}: no extra read");
        }
    }

    /// FR-12: item 1 asks for the mode first, then takes a pasted list;
    /// spaces and commas split it, and the mode stays a per-run value.
    #[test]
    fn item1_asks_the_mode_and_takes_a_pasted_list() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let mut seen: Vec<(String, DownloadMode)> = Vec::new();
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![
            ScriptItem::Line("a".to_string()),
            ScriptItem::Line("https://a/1, https://b/2 0 https://c/3".to_string()),
            ScriptItem::Line(String::new()),
        ]);
        let mut download = |_s: &mut Obj, url: &str, _io: &mut Io, mode: DownloadMode| -> i32 {
            seen.push((url.to_string(), mode));
            0
        };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world(&path, "2.0.2", false, false, None);
        let outcome = {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act("1", &mut s, &mut io, &w, &mut download, &mut update).unwrap()
        };
        assert!(matches!(outcome, ActOutcome::Repaint(false)));
        assert_eq!(
            seen,
            vec![
                ("https://a/1".to_string(), DownloadMode::AudioOnly),
                ("https://b/2".to_string(), DownloadMode::AudioOnly),
                ("https://c/3".to_string(), DownloadMode::AudioOnly),
            ]
        );
        assert_eq!(config::get(&s, "run_mode"), None, "the mode is per run");
        let text = rec.text();
        assert!(text.contains("mode: audio only"), "{text}");
        assert!(text.contains("url 1 of 3"), "{text}");
        // the choices take two lines so the prompt stays inside the box
        let choices = "  download type - 0 video with sound, a audio only,";
        let ask = "  v video only, s summary (enter = 0): ";
        assert!(text.contains(choices), "{text}");
        assert_eq!(reader.prompts[0], ask, "the prompt is the second line");
        assert_eq!(reader.prompts.len(), 3, "mode, url 1, url 4");
        assert!(
            choices.chars().count() < WIDTH as usize && ask.chars().count() < WIDTH as usize,
            "both mode lines stay inside the box width"
        );
    }

    /// FR-12: an unknown answer at the mode prompt says the four keys and
    /// asks again; enter keeps video with sound.
    #[test]
    fn item1_repeats_an_unknown_mode_key() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let mut seen: Vec<(String, DownloadMode)> = Vec::new();
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![
            ScriptItem::Line("x".to_string()),
            ScriptItem::Line("v".to_string()),
            ScriptItem::Line("https://a/1".to_string()),
            ScriptItem::Line(String::new()),
        ]);
        let mut download = |_s: &mut Obj, url: &str, _io: &mut Io, mode: DownloadMode| -> i32 {
            seen.push((url.to_string(), mode));
            0
        };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world(&path, "2.0.2", false, false, None);
        {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act("1", &mut s, &mut io, &w, &mut download, &mut update).unwrap();
        }
        assert_eq!(
            seen,
            vec![("https://a/1".to_string(), DownloadMode::VideoOnly)]
        );
        assert!(rec.text().contains("choose 0, a, v or s"));
    }

    /// FR-23 and the list form: the direct keys take every url on the
    /// clipboard, in paste order, and say which one is running.
    #[test]
    fn quick_keys_take_a_clipboard_list() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let clip = || Some("https://a/1, https://b/2 0 https://c/3".to_string());
        let mut seen: Vec<(String, DownloadMode)> = Vec::new();
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![]);
        let mut download = |_s: &mut Obj, url: &str, _io: &mut Io, mode: DownloadMode| -> i32 {
            seen.push((url.to_string(), mode));
            0
        };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world_clip(&path, "2.0.2", false, false, None, &clip);
        let outcome = {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act("v", &mut s, &mut io, &w, &mut download, &mut update).unwrap()
        };
        assert!(matches!(outcome, ActOutcome::Repaint(false)));
        assert_eq!(seen.len(), 3);
        assert!(seen.iter().all(|(_, m)| *m == DownloadMode::VideoOnly));
        assert_eq!(seen[1].0, "https://b/2");
        let text = rec.text();
        assert!(text.contains("url 2 of 3"), "{text}");
        assert_eq!(
            text.matches("ytsumrizer  v2.0.2").count(),
            3,
            "the menu repaints before each link, like item 1: {text}"
        );
        assert_eq!(config::get(&s, "run_mode"), None, "the mode is per run");
    }

    /// The list stops on the first rc 130, like the batch.
    #[test]
    fn quick_keys_stop_the_list_on_escape() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let clip = || Some("https://a/1, https://b/2".to_string());
        let mut seen: Vec<String> = Vec::new();
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![]);
        let mut download = |_s: &mut Obj, url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 {
            seen.push(url.to_string());
            130
        };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world_clip(&path, "2.0.2", false, false, None, &clip);
        {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act("0", &mut s, &mut io, &w, &mut download, &mut update).unwrap();
        }
        assert_eq!(seen, vec!["https://a/1".to_string()]);
    }

    /// Ctrl+C during an item cancels that download with rc -1; the rest of
    /// the clipboard list does not start.
    #[test]
    fn quick_keys_stop_the_list_on_cancel() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let clip = || Some("https://a/1, https://b/2".to_string());
        let mut seen: Vec<String> = Vec::new();
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![]);
        let mut download = |_s: &mut Obj, url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 {
            seen.push(url.to_string());
            -1
        };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world_clip(&path, "2.0.2", false, false, None, &clip);
        {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act("0", &mut s, &mut io, &w, &mut download, &mut update).unwrap();
        }
        assert_eq!(seen, vec!["https://a/1".to_string()]);
    }

    /// The [11,1,11] cursor dance: the ten-line language block is handed
    /// to the reader as the colored `below` block (len(block)+1 = 11 up),
    /// and the verdict rewinds one row, rewrites it, repaints the block
    /// and steps back up.
    #[test]
    fn item7_under_input_cursor_layout() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![
            ScriptItem::Line("y".to_string()),
            ScriptItem::Line("en,8".to_string()),
            ScriptItem::Line(String::new()),
        ]);
        let mut download =
            |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world(&path, "1.5.0", true, true, Some((120, 50)));
        {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            let outcome = act("7", &mut s, &mut io, &w, &mut download, &mut update).unwrap();
            assert!(matches!(outcome, ActOutcome::Repaint(true)));
        }
        let plain = ui::sub_lang_lines(WIDTH);
        assert_eq!(plain.len(), 10);
        let block: Vec<String> = plain.iter().map(|line| c(true, A_DARKGREY, line)).collect();
        let below = reader.belows[1]
            .clone()
            .expect("the lang read gets a below block");
        assert_eq!(below, block, "the colored block goes below the input line");
        let text = rec.text();
        assert!(
            text.contains(&format!("\x1b[{}A", block.len() + 1)),
            "the rewind is len(block)+1"
        );
        assert!(
            text.contains("\x1b[1A\r\x1b[2K"),
            "the verdict rewrites the input row"
        );
        assert!(text.contains("  not a language code, dropped: 8"));
        assert!(text.contains(&format!("\x1b[{}A", block.len() + 1)));
        // the block itself is painted once in the verdict repaint
        assert!(text.contains(&block[0]));
    }

    /// P41: a two-verdict answer (a bad code, then nothing valid left)
    /// rewinds over the block plus both verdict lines, landing back on
    /// the input row; the one-verdict rewind above stays at block+1.
    #[test]
    fn item7_two_verdict_rewind_counts_every_verdict_line() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let mut s = config::defaults();
        std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![
            ScriptItem::Line("y".to_string()),
            ScriptItem::Line("8".to_string()),
            ScriptItem::Line(String::new()),
        ]);
        let mut download =
            |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let w = world(&path, "1.5.0", true, true, Some((120, 50)));
        {
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            act("7", &mut s, &mut io, &w, &mut download, &mut update).unwrap();
        }
        let plain = ui::sub_lang_lines(WIDTH);
        assert_eq!(plain.len(), 10);
        let text = rec.text();
        assert!(text.contains("  not a language code, dropped: 8"), "{text}");
        assert!(text.contains("  nothing valid left, kept en"), "{text}");
        assert!(
            text.contains(&format!("\x1b[{}A", plain.len() + 2)),
            "the rewind counts both verdict lines"
        );
        assert!(
            !text.contains("\x1b[11A"),
            "the one-verdict rewind is not reused: {text}"
        );
        assert_eq!(
            config::get(&s, "subtitle_langs"),
            Some(&Value::Str("en".to_string())),
            "nothing valid kept the stored languages"
        );
    }

    /// The results flag: only an action that paints its own screen sets
    /// results, and then escape wipes the screen with a repaint (item 1
    /// answered "downloads ran").
    #[test]
    fn escape_wipes_results_only_when_set() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let run = |replies: Vec<ScriptItem>| {
            let mut s = config::defaults();
            std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
            let mut rec = RecordingOut::default();
            let mut reader = ScriptedReader::new(replies);
            let mut download =
                |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
            let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
            let mut quiet = |_s: &mut Obj, _io: &mut Io| Ok(());
            let w = world(&path, "1.5.0", false, false, None);
            {
                let mut io = Io {
                    out: &mut rec,
                    reader: &mut reader,
                };
                let code =
                    main_menu(&mut s, &mut io, &w, &mut download, &mut update, &mut quiet).unwrap();
                assert_eq!(code, 0);
            }
            rec.text()
        };

        // item 1 with one url and an empty line runs the batch (no
        // repaint requested); the escape then wipes the screen
        let with_escape = run(vec![
            ScriptItem::Line("1".to_string()),
            ScriptItem::Line(String::new()),
            ScriptItem::Line("https://a/1".to_string()),
            ScriptItem::Line(String::new()),
            ScriptItem::Escape,
            ScriptItem::Line("14".to_string()),
        ]);
        let headers_with = with_escape.matches("ytsumrizer  v1.5.0").count();
        assert_eq!(headers_with, 5, "boot + 3 batch paints + escape wipe");

        // the same session without the escape never repaints again
        let no_escape = run(vec![
            ScriptItem::Line("1".to_string()),
            ScriptItem::Line(String::new()),
            ScriptItem::Line("https://a/1".to_string()),
            ScriptItem::Line(String::new()),
            ScriptItem::Line("14".to_string()),
        ]);
        let headers_without = no_escape.matches("ytsumrizer  v1.5.0").count();
        assert_eq!(headers_without, 4, "boot + 3 batch paints");
    }

    #[test]
    fn main_menu_outcomes() {
        let tmp = TempConfig::new();
        let path = tmp.config_path();
        let run = |replies: Vec<ScriptItem>| {
            let mut s = config::defaults();
            std::fs::write(&path, config::render_settings_file(&s)).expect("seed");
            let mut rec = RecordingOut::default();
            let mut reader = ScriptedReader::new(replies);
            let mut download =
                |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
            let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
            let mut quiet = |_s: &mut Obj, _io: &mut Io| Ok(());
            let w = world(&path, "1.5.0", false, false, None);
            let mut io = Io {
                out: &mut rec,
                reader: &mut reader,
            };
            (
                main_menu(&mut s, &mut io, &w, &mut download, &mut update, &mut quiet),
                rec.text(),
            )
        };

        // quit exits zero and says bye
        let (result, text) = run(vec![ScriptItem::Line("14".to_string())]);
        assert_eq!(result.unwrap(), 0);
        assert!(text.contains("bye. defaults saved to "));

        // EOF at the main prompt is caught: a newline and exit 0
        let (result, text) = run(vec![ScriptItem::Eof]);
        assert_eq!(result.unwrap(), 0);
        assert!(text.ends_with('\n'));

        // Ctrl+C at the main prompt is caught the same way
        let (result, _) = run(vec![ScriptItem::Interrupted]);
        assert_eq!(result.unwrap(), 0);

        // EOF inside a submenu propagates (python's uncaught traceback
        // path; the port exits 1 with one stderr line in main.rs)
        let (result, _) = run(vec![ScriptItem::Line("7".to_string()), ScriptItem::Eof]);
        assert!(matches!(result, Err(MenuErr::Eof)));

        let (result, _) = run(vec![
            ScriptItem::Line("7".to_string()),
            ScriptItem::Interrupted,
        ]);
        assert!(matches!(result, Err(MenuErr::Interrupted)));

        // the batch url prompt propagates both shapes like every other
        // submenu prompt (the empty line picks the full mode first)
        let (result, _) = run(vec![
            ScriptItem::Line("1".to_string()),
            ScriptItem::Line(String::new()),
            ScriptItem::Eof,
        ]);
        assert!(matches!(result, Err(MenuErr::Eof)));
        let (result, _) = run(vec![
            ScriptItem::Line("1".to_string()),
            ScriptItem::Line(String::new()),
            ScriptItem::Interrupted,
        ]);
        assert!(matches!(result, Err(MenuErr::Interrupted)));

        // escape inside a submenu is GoBack: the menu repaints
        let tmp2 = TempConfig::new();
        let path2 = tmp2.config_path();
        let mut s = config::defaults();
        std::fs::write(&path2, config::render_settings_file(&s)).expect("seed");
        let mut rec = RecordingOut::default();
        let mut reader = ScriptedReader::new(vec![
            ScriptItem::Line("7".to_string()),
            ScriptItem::Escape,
            ScriptItem::Line("14".to_string()),
        ]);
        let mut download =
            |_s: &mut Obj, _url: &str, _io: &mut Io, _mode: DownloadMode| -> i32 { 0 };
        let mut update = |_s: &mut Obj, _io: &mut Io| -> Result<(), MenuErr> { Ok(()) };
        let mut quiet = |_s: &mut Obj, _io: &mut Io| Ok(());
        let w = world(&path2, "1.5.0", false, false, None);
        let mut io = Io {
            out: &mut rec,
            reader: &mut reader,
        };
        assert_eq!(
            main_menu(&mut s, &mut io, &w, &mut download, &mut update, &mut quiet).unwrap(),
            0
        );
        assert_eq!(
            rec.text().matches("ytsumrizer  v1.5.0").count(),
            2,
            "GoBack repaints the menu"
        );
    }
}
