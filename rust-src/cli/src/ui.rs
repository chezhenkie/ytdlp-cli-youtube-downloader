//! User interface, pure half (specsheet section 4, layer 7; FR-2, FR-12,
//! audit F10): menu rows, path shortening, the subtitle language block
//! and batch rows. The stateful UI (menu_items, render, act) lands with
//! its phase; the row builders here are pure and column-width correct so
//! the differential harness can drive them with and without color.

use crate::args::{KNOWN_LANG_CODES, clean_url, playlist_max_items};
use crate::config::{self, Obj, Value};
use crate::resolve::ShapeKind;
use crate::term::{
    A_AMBER, A_AMBER_DARK, A_DARKGREY, A_GREY, A_LBLUE, c, control_safe, cut_to_width, dwidth,
    tail_to_width,
};

/// The menu box width (WIDTH in the python source; a pinned constant).
pub const WIDTH: i64 = 64;

/// Selection box: amber `[x]` when chosen, plain `[ ]` otherwise.
pub fn sel_mark(sel: bool, use_color: bool) -> String {
    if sel {
        c(use_color, A_AMBER, "[x]")
    } else {
        "[ ]".to_string()
    }
}

/// One menu row: label, value, padded to the box width. Values are cut or
/// tail-cut by display columns (audit F10), so a CJK or emoji value cannot
/// break the box. The rows carry no side bars; the horizontal rules frame
/// the block.
pub fn menu_line(idx: i64, label: &str, value: &str, grey: bool, use_color: bool) -> String {
    // settings text is user-file text: controls never reach the paint
    // (P05), and the width math below then stays honest
    let cleaned = control_safe(value);
    let value = cleaned.as_str();
    let plain = format!(" {idx:>2}  {label}");
    let left = if grey {
        c(use_color, A_GREY, &plain)
    } else {
        plain.clone()
    };
    let mut maxv = WIDTH - dwidth(&plain) - 3;
    if maxv < 1 {
        maxv = 1;
    }
    let value = if dwidth(value) > maxv {
        if maxv > 3 {
            format!("...{}", tail_to_width(value, maxv - 3))
        } else {
            cut_to_width(value, maxv)
        }
    } else {
        value.to_string()
    };
    let mut pad = WIDTH - dwidth(&plain) - dwidth(&value);
    if pad < 1 {
        pad = 1;
    }
    format!("{left}{}{value}", " ".repeat(pad as usize))
}

/// A fixed key row above the numbered rows: one string, no value column.
/// The padding math is menu_line's; `color` is the row's amber.
fn key_row(text: &str, color: &str, use_color: bool) -> String {
    let mut pad = WIDTH - dwidth(text);
    if pad < 1 {
        pad = 1;
    }
    format!("{}{}", c(use_color, color, text), " ".repeat(pad as usize))
}

/// The v2.0.2 quick-paste row (FR-17): it takes the place of the blank
/// top box row and is a little darker than the box amber.
pub const QUICK_ROW_TEXT: &str = "  0  press zero '0' for video and subtitles";

pub fn quick_row(use_color: bool) -> String {
    key_row(QUICK_ROW_TEXT, A_AMBER_DARK, use_color)
}

/// The FR-22 summary row: it sits directly above the one-off mode rows in
/// the same dark amber. One keypress takes the clipboard link and asks
/// for subtitles first; the stripped text is the answer.
pub const SUMMARY_ROW_TEXT: &str = "  s  press 's' for stripped summary/agent subtitle";

pub fn summary_row(use_color: bool) -> String {
    key_row(SUMMARY_ROW_TEXT, A_AMBER_DARK, use_color)
}

/// The one-off audio row: it runs the clipboard link as audio only and
/// leaves the settings alone, so the row sits in the brighter amber.
pub const AUDIO_ROW_TEXT: &str = "  a  press 'a' for audio only";

pub fn audio_row(use_color: bool) -> String {
    key_row(AUDIO_ROW_TEXT, A_AMBER, use_color)
}

/// The one-off video row: video without sound, settings untouched.
pub const VIDEO_ROW_TEXT: &str = "  v  press 'v' for video only";

pub fn video_row(use_color: bool) -> String {
    key_row(VIDEO_ROW_TEXT, A_AMBER, use_color)
}

/// The one notice line above the four key rows: a light blue, centered
/// sentence that names the clipboard as the source of every direct run.
pub const CLIPBOARD_HEADER_TEXT: &str = "press for direct download from clipboard:";

pub fn clipboard_header(use_color: bool) -> String {
    let pad = WIDTH - dwidth(CLIPBOARD_HEADER_TEXT);
    let left = pad / 2;
    let right = pad - left;
    format!(
        "{}{}{}",
        " ".repeat(left as usize),
        c(use_color, A_LBLUE, CLIPBOARD_HEADER_TEXT),
        " ".repeat(right as usize)
    )
}

/// The static notice under the box: the four direct-download keys keep
/// the colours of their menu rows, the sentence around them is light
/// blue, and the clipboard clause opens the second line.
pub fn direct_notice_lines(use_color: bool) -> Vec<String> {
    let blue = |text: &str| c(use_color, A_LBLUE, text);
    let key = |text: &str, color: &str| c(use_color, color, text);
    let mut first = String::new();
    first.push_str(&blue("  direct downloads "));
    first.push_str(&key("'s'", A_AMBER_DARK));
    first.push_str(&blue(" "));
    first.push_str(&key("'a'", A_AMBER));
    first.push_str(&blue(" "));
    first.push_str(&key("'v'", A_AMBER));
    first.push_str(&blue(" "));
    first.push_str(&key("'0'", A_AMBER_DARK));
    first.push_str(&blue(" take several urls"));
    vec![
        first,
        blue("  from the clipboard, separated by spaces or commas."),
    ]
}

/// Path for menu item 5: always `...<sep><folder name>`.
pub fn short_path(p: &str, maxv: i64, is_windows: bool) -> String {
    let sep = if is_windows { "\\" } else { "/" };
    let normalized = p.replace('/', sep);
    let parts: Vec<&str> = normalized.split(sep).filter(|x| !x.is_empty()).collect();
    let name = parts.last().copied().unwrap_or("downloads");
    let out = format!("...{sep}{name}");
    if dwidth(&out) <= maxv {
        out
    } else {
        cut_to_width(&out, maxv)
    }
}

/// The subtitle code reference for menu item 7: every known code, space
/// separated, alphabetical, filled to the box width. Pure, so the
/// selftest can pin the layout without a tty.
pub fn sub_lang_lines(width: i64) -> Vec<String> {
    let mut lines = Vec::new();
    let mut row = String::new();
    for code in KNOWN_LANG_CODES {
        if row.is_empty() {
            row = (*code).to_string();
        } else if (row.chars().count() + 1 + code.chars().count()) as i64 + 2 <= width {
            row.push(' ');
            row.push_str(code);
        } else {
            lines.push(format!("  {row}"));
            row = (*code).to_string();
        }
    }
    if !row.is_empty() {
        lines.push(format!("  {row}"));
    }
    lines
}

/// One numbered row of the multi-url list (FR-12): the url, or an error
/// row when the entry holds no http(s) link. A wrong paste is kept in the
/// list and marked, never dropped. A long link is cut to the box width so
/// the row never wraps the screen.
pub fn batch_row(n: i64, text: &str, use_color: bool) -> String {
    let url = clean_url(Some(text));
    let plain = format!("  {n}  ");
    let head = c(use_color, A_GREY, &plain);
    match url {
        Some(url) if !url.is_empty() => {
            let max = WIDTH - dwidth(&plain);
            head + &fit_tail(&url, max)
        }
        _ => head + &c(use_color, A_AMBER, "error in url"),
    }
}

/// The per-run header of a url list: grey `url i of n`, the url plain,
/// cut to the box width.
pub fn url_head(i: usize, total: usize, url: &str, use_color: bool) -> String {
    let plain = format!("  url {} of {}  ", i + 1, total);
    let max = WIDTH - dwidth(&plain);
    c(use_color, A_GREY, &plain) + &fit_tail(url, max)
}

/// `text` cut to `max` display columns; a cut keeps the start and ends
/// with an ellipsis.
fn fit_tail(text: &str, max: i64) -> String {
    if dwidth(text) <= max {
        text.to_string()
    } else if max > 3 {
        format!("{}...", cut_to_width(text, max - 3))
    } else {
        cut_to_width(text, max)
    }
}

/// One row of a `pick_list` choice block: `    [x]  2  option`. The
/// python builds this inline in `pick_list`; the port separates the row
/// shape so twins can pin it and phase 6 reuses it.
pub fn pick_row(option: &str, current: &str, index: i64, use_color: bool) -> String {
    format!(
        "    {} {index:>2}  {option}",
        sel_mark(option == current, use_color)
    )
}

/// python `onoff(flag)`: "on" for a truthy raw value, "off" otherwise.
pub fn onoff(flag: Option<&Value>) -> String {
    if flag.is_some_and(config::py_truthy) {
        "on".to_string()
    } else {
        "off".to_string()
    }
}

/// `menu_summary(s)`: the one-line download summary (phase 7 shows it).
pub fn menu_summary(s: &Obj) -> Result<String, ShapeKind> {
    let container = required(s, "video_container")?;
    let res = required(s, "video_resolution")?;
    Ok(format!(
        "{} {}p",
        config::py_str(container),
        config::py_str(res)
    ))
}

/// A key the loaded settings always carries; missing is python's
/// KeyError and stays out of contract (recorded, phase-5 style).
fn required<'a>(s: &'a Obj, key: &str) -> Result<&'a Value, ShapeKind> {
    config::get(s, key).ok_or(ShapeKind::TypeError)
}

/// One menu row: (number, label, value, grey).
pub struct MenuRow {
    pub idx: i64,
    pub label: String,
    pub value: String,
    pub grey: bool,
}

/// `menu_items(s)`: the menu rows, numbered 1 to 14. `outdir` is the
/// resolved output folder (python calls resolve_outdir here; the port
/// takes the phase-4 answer as a parameter). Values render through
/// py_str so a hand-edited raw value cannot diverge.
pub fn menu_items(s: &Obj, outdir: &str, is_windows: bool) -> Result<Vec<MenuRow>, ShapeKind> {
    let res = required(s, "video_resolution")?;
    let res_text = config::py_str(res);
    let (container, media) = (
        config::py_str(required(s, "video_container")?),
        if res_text == "best" {
            "best".to_string()
        } else {
            format!("{res_text}p")
        },
    );
    let playlist = config::get(s, "playlist").is_some_and(config::py_truthy);
    let pl = if playlist {
        let n = playlist_max_items(s)?;
        if n <= 0 {
            "on (all)".to_string()
        } else {
            format!("on (max {n})")
        }
    } else {
        "off".to_string()
    };
    let maxv = WIDTH - "  5  output folder".chars().count() as i64 - 3;
    let rows = vec![
        MenuRow {
            idx: 1,
            label: "add multiple youtube urls".to_string(),
            value: String::new(),
            grey: false,
        },
        MenuRow {
            idx: 2,
            label: "format container".to_string(),
            value: container,
            grey: true,
        },
        MenuRow {
            idx: 3,
            label: "video resolution".to_string(),
            value: media,
            grey: true,
        },
        MenuRow {
            idx: 4,
            label: "audio format".to_string(),
            value: config::py_str(required(s, "audio_format")?),
            grey: true,
        },
        MenuRow {
            idx: 5,
            label: "output folder".to_string(),
            value: short_path(outdir, maxv, is_windows),
            grey: true,
        },
        MenuRow {
            idx: 6,
            label: "filename template".to_string(),
            value: config::py_str(required(s, "filename_template")?),
            grey: true,
        },
        MenuRow {
            idx: 7,
            label: "subtitles".to_string(),
            value: format!(
                "{} ({})",
                onoff(config::get(s, "subtitles")),
                config::py_str(required(s, "subtitle_langs")?)
            ),
            grey: true,
        },
        MenuRow {
            idx: 8,
            label: "srt timecode stripper".to_string(),
            value: format!(
                "{} ({})",
                onoff(config::get(s, "srt_stripper")),
                config::srt_mode(config::get(s, "srt_stripper_mode"))
            ),
            grey: true,
        },
        MenuRow {
            idx: 9,
            label: "download info field".to_string(),
            value: onoff(config::get(s, "info_field")),
            grey: true,
        },
        MenuRow {
            idx: 10,
            label: "playlist on/off".to_string(),
            value: pl,
            grey: true,
        },
        MenuRow {
            idx: 11,
            label: "reset defaults".to_string(),
            value: "config/settings.json".to_string(),
            grey: true,
        },
        MenuRow {
            idx: 12,
            label: "update yt-dlp + cli".to_string(),
            value: String::new(),
            grey: true,
        },
        MenuRow {
            idx: 13,
            label: "auto update".to_string(),
            value: onoff(config::get(s, "auto_update")),
            grey: true,
        },
        MenuRow {
            idx: 14,
            label: "quit".to_string(),
            value: String::new(),
            grey: false,
        },
    ];
    Ok(rows)
}

/// `header()`: the two dotted lines and the centered title. `version` is
/// the product version the binary carries (python reads module VERSION;
/// the port takes it as a parameter so the arm can pin the layout).
pub fn header_lines(version: &str, use_color: bool) -> Vec<String> {
    let title = format!("ytsumrizer  v{version}");
    let text = format!(" {title} ");
    let pad = WIDTH - text.chars().count() as i64;
    let left = pad / 2;
    let right = pad - left;
    let div = "-".repeat((WIDTH + 2) as usize);
    let line = format!(
        "{}{}{}",
        " ".repeat(left as usize),
        c(use_color, A_AMBER, &text),
        " ".repeat(right as usize)
    );
    vec![
        c(use_color, A_LBLUE, &div),
        line,
        c(use_color, A_LBLUE, &div),
    ]
}

/// `hint(s)`: grey detail lines, above the input field. `outdir` is the
/// resolved output folder (python's hint resolves it here; the port takes
/// the phase-4 answer as a parameter).
pub fn hint_lines(outdir: &str, use_color: bool) -> Vec<String> {
    let div = "-".repeat((WIDTH + 2) as usize);
    let l1 = "change download location by choosing menu item: 5";
    let l2 = format!("DL location: {}", control_safe(outdir));
    vec![
        c(use_color, A_DARKGREY, l1),
        c(use_color, A_DARKGREY, &l2),
        c(use_color, A_LBLUE, &div),
    ]
}

/// `render(s)`: header, the clipboard notice, the FR-22 summary row, the
/// two one-off mode rows, the FR-17 quick-paste row, the copied grey rule,
/// the 14 numbered rows, the escape hint, the box bottom rule and the
/// static notice. Returns the lines; the caller prints them.
pub fn render_lines(
    version: &str,
    s: &Obj,
    outdir: &str,
    is_windows: bool,
    use_color: bool,
) -> Result<Vec<String>, ShapeKind> {
    let mut lines = header_lines(version, use_color);
    lines.push(clipboard_header(use_color));
    // FR-22, the one-off modes and FR-17: the key rows take the blank top
    // row's place
    lines.push(summary_row(use_color));
    lines.push(audio_row(use_color));
    lines.push(video_row(use_color));
    lines.push(quick_row(use_color));
    // the key block closes with the same grey rule as the box bottom
    lines.push(c(use_color, A_DARKGREY, &"-".repeat((WIDTH + 2) as usize)));
    for row in menu_items(s, outdir, is_windows)? {
        lines.push(menu_line(
            row.idx, &row.label, &row.value, row.grey, use_color,
        ));
    }
    let desc = "press escape to exit submenu";
    let pad = WIDTH - desc.chars().count() as i64;
    let left = pad / 2;
    let right = pad - left;
    lines.push(format!(
        "{}{}{}",
        " ".repeat(left as usize),
        c(use_color, A_LBLUE, desc),
        " ".repeat(right as usize)
    ));
    lines.push(c(use_color, A_DARKGREY, &"-".repeat((WIDTH + 2) as usize)));
    lines.extend(direct_notice_lines(use_color));
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip_ansi(text: &str) -> String {
        let mut out = String::new();
        let mut chars = text.chars();
        while let Some(ch) = chars.next() {
            if ch == '\x1b' {
                for c in chars.by_ref() {
                    if c == 'm' {
                        break;
                    }
                }
            } else {
                out.push(ch);
            }
        }
        out
    }

    /// Full strings for the barless rows, colored and plain.
    #[test]
    fn menu_line_matches_the_pins() {
        assert_eq!(
            menu_line(1, "x", "plain", true, true),
            format!("\x1b[38;5;250m  1  x\x1b[0m{}plain", " ".repeat(53))
        );
        assert_eq!(
            menu_line(1, "x", "plain", true, false),
            format!("  1  x{}plain", " ".repeat(53))
        );
        // plain = "  5  output folder" is 18 columns, the value 13; the
        // pad is 64 - 18 - 13 = 33.
        assert_eq!(
            menu_line(5, "output folder", "...\\Downloads", true, true),
            format!(
                "\x1b[38;5;250m  5  output folder\x1b[0m{}...\\Downloads",
                " ".repeat(33)
            )
        );
    }

    /// F10: a wide value stays inside the box; the stripped row is
    /// exactly WIDTH columns in every case.
    #[test]
    fn menu_line_keeps_the_box_width_with_wide_values() {
        let wide = "\u{4e00}";
        for row in [
            menu_line(1, "x", "plain", true, true),
            menu_line(1, "x", &wide.repeat(100), true, true),
            menu_line(1, "x", "plain", false, false),
            menu_line(13, "quit", "", true, false),
        ] {
            assert_eq!(dwidth(&strip_ansi(&row)), WIDTH, "row: {row:?}");
        }
        let row = menu_line(1, "x", &wide.repeat(100), true, false);
        assert!(row.contains("..."), "tail-cut keeps the ellipsis: {row}");
        assert!(!row.contains('|'), "no side bars: {row:?}");
    }

    #[test]
    fn short_path_shows_only_the_folder_name() {
        assert_eq!(short_path("C:\\Users\\x\\Videos", 40, true), "...\\Videos");
        assert_eq!(short_path("/home/u/Videos", 40, false), ".../Videos");
        assert_eq!(short_path("C:/mixed\\path/Videos", 40, true), "...\\Videos");
        assert_eq!(short_path("", 40, true), "...\\downloads");
        let long = short_path(&format!("C:\\x\\{}", "\u{4e00}".repeat(40)), 10, true);
        assert_eq!(dwidth(&long), 10);
    }

    #[test]
    fn sub_lang_lines_match_selftest_pins() {
        let lines = sub_lang_lines(WIDTH);
        assert!(!lines.is_empty());
        assert!(lines.iter().all(|l| l.chars().count() as i64 <= WIDTH));
        assert!(
            lines
                .iter()
                .all(|l| l.starts_with("  ") && !l.trim().contains("  ") && l.trim_end() == l)
        );
        let flat: Vec<&str> = lines.iter().flat_map(|l| l.split_whitespace()).collect();
        assert_eq!(flat, KNOWN_LANG_CODES, "whole reference, alphabetical");
        assert_eq!(flat.len(), 191);
        assert_eq!(lines[0].chars().count() as i64, WIDTH);
        assert_eq!(lines.len(), 10);
        assert!(sub_lang_lines(24).iter().all(|l| l.chars().count() <= 24));
    }

    /// Strings recorded from the reference (scratch probe, 2026-10-14).
    #[test]
    fn batch_row_matches_the_reference_strings() {
        assert_eq!(
            batch_row(2, "nope", true),
            "\x1b[38;5;250m  2  \x1b[0m\x1b[38;5;214merror in url\x1b[0m"
        );
        assert_eq!(batch_row(2, "nope", false), "  2  error in url");
        assert_eq!(
            batch_row(1, "https://x/y", true),
            "\x1b[38;5;250m  1  \x1b[0mhttps://x/y"
        );
        assert!(batch_row(1, "https://x/y", true).ends_with("https://x/y"));
        // "https://,,," rstrips to a bare "https://" with no host, so it
        // is an error row like any entry holding no http(s) link (P38)
        assert_eq!(batch_row(3, "https://,,,", false), "  3  error in url");
        assert_eq!(batch_row(3, "https://", false), "  3  error in url");
    }

    /// A link longer than the box is cut to the box width, and the run
    /// header keeps its prefix and fits too (FR-12, FR-24).
    #[test]
    fn url_rows_fit_the_box() {
        let long = format!("https://youtu.be/{}", "a".repeat(120));
        for row in [
            batch_row(12, &long, false),
            batch_row(1, &long, true),
            url_head(11, 12, &long, false),
            url_head(1, 2, &long, true),
        ] {
            assert!(dwidth(&strip_ansi(&row)) <= WIDTH, "row: {row:?}");
            assert!(row.contains("..."), "cut row keeps the ellipsis: {row}");
            assert!(strip_ansi(&row).starts_with("  "), "indent stays: {row:?}");
        }
        assert!(url_head(1, 2, "https://x/y", false).ends_with("https://x/y"));
    }

    /// Rows recorded from the reference's pick_list with a stubbed
    /// read_esc, colored and plain (scratch probe, 2026-10-14).
    #[test]
    fn pick_rows_match_the_reference_strings() {
        assert_eq!(
            pick_row("mkv", "mkv", 2, true),
            "    \x1b[38;5;214m[x]\x1b[0m  2  mkv"
        );
        assert_eq!(pick_row("mkv", "mkv", 2, false), "    [x]  2  mkv");
        assert_eq!(pick_row("mp4", "mkv", 1, false), "    [ ]  1  mp4");
        assert_eq!(pick_row("best", "mkv", 10, false), "    [ ] 10  best");
    }

    /// FR-17 pins: the quick-paste row's exact bytes in both color modes
    /// and its box width (WIDTH columns stripped).
    #[test]
    fn quick_row_matches_the_pins() {
        assert_eq!(
            quick_row(false),
            format!("{QUICK_ROW_TEXT}{}", " ".repeat(21))
        );
        assert_eq!(
            quick_row(true),
            format!("\x1b[38;5;208m{QUICK_ROW_TEXT}\x1b[0m{}", " ".repeat(21))
        );
        for row in [quick_row(false), quick_row(true)] {
            assert_eq!(dwidth(&strip_ansi(&row)), WIDTH, "row: {row:?}");
        }
        assert_eq!(
            QUICK_ROW_TEXT, "  0  press zero '0' for video and subtitles",
            "the row names the full mode"
        );
    }

    /// FR-22: the summary row uses the same dark amber and the same box
    /// width; its text names the key and the stripped-agent summary.
    #[test]
    fn summary_row_matches_the_pins() {
        assert_eq!(
            summary_row(false),
            format!("{SUMMARY_ROW_TEXT}{}", " ".repeat(14))
        );
        assert_eq!(
            summary_row(true),
            format!("\x1b[38;5;208m{SUMMARY_ROW_TEXT}\x1b[0m{}", " ".repeat(14))
        );
        for row in [summary_row(false), summary_row(true)] {
            assert_eq!(dwidth(&strip_ansi(&row)), WIDTH, "row: {row:?}");
        }
        assert!(SUMMARY_ROW_TEXT.starts_with("  s  press 's'"));
    }

    /// The one-off mode rows: box width, the brighter box amber that sets
    /// them apart, and the shortened audio copy.
    #[test]
    fn audio_and_video_rows_match_the_pins() {
        assert_eq!(
            audio_row(false),
            format!("{AUDIO_ROW_TEXT}{}", " ".repeat(35))
        );
        assert_eq!(
            audio_row(true),
            format!("\x1b[38;5;214m{AUDIO_ROW_TEXT}\x1b[0m{}", " ".repeat(35))
        );
        assert_eq!(
            video_row(false),
            format!("{VIDEO_ROW_TEXT}{}", " ".repeat(35))
        );
        assert_eq!(
            video_row(true),
            format!("\x1b[38;5;214m{VIDEO_ROW_TEXT}\x1b[0m{}", " ".repeat(35))
        );
        for row in [
            audio_row(false),
            audio_row(true),
            video_row(false),
            video_row(true),
        ] {
            assert_eq!(dwidth(&strip_ansi(&row)), WIDTH, "row: {row:?}");
        }
        assert_eq!(AUDIO_ROW_TEXT, "  a  press 'a' for audio only");
    }

    /// The clipboard notice: one light blue, centered line above the key
    /// rows, exactly the box width so the frame stays even.
    #[test]
    fn clipboard_header_matches_the_pins() {
        assert_eq!(
            clipboard_header(false),
            format!(
                "{}{}{}",
                " ".repeat(11),
                CLIPBOARD_HEADER_TEXT,
                " ".repeat(12)
            )
        );
        assert_eq!(
            clipboard_header(true),
            format!(
                "{}\x1b[38;5;117m{CLIPBOARD_HEADER_TEXT}\x1b[0m{}",
                " ".repeat(11),
                " ".repeat(12)
            )
        );
        for line in [clipboard_header(false), clipboard_header(true)] {
            assert_eq!(dwidth(&strip_ansi(&line)), WIDTH, "line: {line:?}");
        }
        assert_eq!(
            CLIPBOARD_HEADER_TEXT,
            "press for direct download from clipboard:"
        );
    }

    /// The static notice under the box stays as it was: two lines, the
    /// four keys in their row colours and the clipboard clause.
    #[test]
    fn direct_notice_matches_the_pins() {
        assert_eq!(
            direct_notice_lines(false),
            vec![
                "  direct downloads 's' 'a' 'v' '0' take several urls".to_string(),
                "  from the clipboard, separated by spaces or commas.".to_string(),
            ]
        );
        for line in direct_notice_lines(false) {
            assert!(dwidth(&line) <= WIDTH, "notice line over the box: {line:?}");
        }
        let colored = direct_notice_lines(true);
        assert_eq!(colored.len(), 2);
        assert_eq!(
            colored[0],
            "\x1b[38;5;117m  direct downloads \x1b[0m\x1b[38;5;208m's'\x1b[0m\x1b[38;5;117m \x1b[0m\x1b[38;5;214m'a'\x1b[0m\x1b[38;5;117m \x1b[0m\x1b[38;5;214m'v'\x1b[0m\x1b[38;5;117m \x1b[0m\x1b[38;5;208m'0'\x1b[0m\x1b[38;5;117m take several urls\x1b[0m"
        );
        assert_eq!(
            colored[1],
            "\x1b[38;5;117m  from the clipboard, separated by spaces or commas.\x1b[0m"
        );
    }

    /// The key rows sit directly after the 3 header lines, with the
    /// clipboard notice on top; the copied grey rule closes the key block
    /// above row 1 and the box bottom rule stays before the static notice.
    #[test]
    fn render_paints_the_key_rows_in_the_blank_rows_place() {
        let s = config::defaults();
        for use_color in [false, true] {
            let lines = render_lines("2.0.2", &s, "/x/Downloads", false, use_color).unwrap();
            assert_eq!(lines[3], clipboard_header(use_color));
            assert_eq!(lines[4], summary_row(use_color));
            assert_eq!(lines[5], audio_row(use_color));
            assert_eq!(lines[6], video_row(use_color));
            assert_eq!(lines[7], quick_row(use_color));
            let rule = c(use_color, A_DARKGREY, &"-".repeat((WIDTH + 2) as usize));
            assert_eq!(lines[8], rule, "the copied rule closes the key block");
            assert!(
                lines[9].contains("  1  add multiple youtube urls"),
                "{:?}",
                lines[9]
            );
            assert_eq!(
                lines.len(),
                27,
                "header 3 + notice + four key rows + rule + 14 rows + hint + rule + notice 2"
            );
            assert_eq!(
                strip_ansi(&lines[23]).trim(),
                "press escape to exit submenu"
            );
            assert_eq!(lines[24], rule, "the box bottom rule stays");
            assert_eq!(&lines[25..], &direct_notice_lines(use_color)[..]);
            assert_eq!(
                lines
                    .iter()
                    .filter(|l| strip_ansi(l) == "-".repeat((WIDTH + 2) as usize))
                    .count(),
                4,
                "two header rules, the copied rule and the bottom rule"
            );
            for line in &lines {
                assert!(!strip_ansi(line).contains('|'), "no side bars: {line:?}");
            }
        }
    }

    #[test]
    fn hint_lines_carry_the_output_location() {
        let lines = hint_lines("/x/Downloads", false);
        assert_eq!(lines.len(), 3, "two grey, one rule");
        assert!(lines[0].contains("menu item: 5"));
        assert!(lines[1].starts_with("DL location: /x/Downloads"));
    }

    /// P05: a settings value carrying ESC reaches the row stripped,
    /// and a hint outdir with controls paints clean.
    #[test]
    fn settings_values_paint_without_controls() {
        let mut s = config::defaults();
        config::set(
            &mut s,
            "filename_template",
            Value::Str("%(title)s\x1b[31m\x07".to_string()),
        );
        let rows = menu_items(&s, "/x/Downloads", false).unwrap();
        let row = rows.iter().find(|r| r.idx == 6).unwrap();
        // the row paints through menu_line, which strips controls
        let line = menu_line(6, "filename template", &row.value, true, false);
        assert!(!strip_ansi(&line).contains('\x1b'), "painted row: {line:?}");
        assert!(!strip_ansi(&line).contains('\x07'), "painted row: {line:?}");
        let direct = menu_line(6, "filename template", "%(title)s\x1b[31m\x07", true, false);
        assert!(
            !strip_ansi(&direct).contains('\x1b'),
            "painted row: {direct:?}"
        );
        let hints = hint_lines("/x/Down\x1b[31mloads", false);
        assert!(
            hints[1].starts_with("DL location: /x/Down[31mloads"),
            "hint outdir stripped: {:?}",
            hints[1]
        );
        assert!(!strip_ansi(&hints[1]).contains('\x1b'));
    }
}
