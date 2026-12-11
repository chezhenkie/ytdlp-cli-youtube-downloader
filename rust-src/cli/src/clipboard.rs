//! System clipboard read for the FR-17 quick-paste row: one function,
//! no state. Windows reads the Win32 clipboard (CF_UNICODETEXT) through
//! windows-sys; posix asks the first of wl-paste/xclip/xsel/pbpaste that
//! is on PATH and answers. None on every failure - the menu reports it.

/// The clipboard payload as text: None for a zero-length payload, as
/// the unix branch answers below and `read_clipboard` promises -
/// `Some("")` downstream reads as a pasted empty url (P46).
#[cfg(any(windows, test))]
fn clipboard_text(payload: &[u16]) -> Option<String> {
    if payload.is_empty() {
        return None;
    }
    Some(String::from_utf16_lossy(payload))
}

/// The clipboard's text, or None when there is none: a refused
/// clipboard open, non-text data or empty text.
#[cfg(windows)]
pub fn read_clipboard() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    // CF_UNICODETEXT
    const FORMAT: u32 = 13;
    // another app may hold the clipboard open for a moment
    const ATTEMPTS: u32 = 3;
    // SAFETY: every handle is checked before use, the text length is
    // read from GlobalSize, and the clipboard is closed on every path.
    unsafe {
        if IsClipboardFormatAvailable(FORMAT) == 0 {
            return None;
        }
        let mut opened = false;
        for attempt in 0..ATTEMPTS {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            if attempt + 1 < ATTEMPTS {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        if !opened {
            return None;
        }
        let handle = GetClipboardData(FORMAT);
        let mut text = None;
        if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if !ptr.is_null() {
                let max = GlobalSize(handle) / 2;
                let mut len = 0usize;
                while len < max && ptr.add(len).read() != 0 {
                    len += 1;
                }
                text = clipboard_text(std::slice::from_raw_parts(ptr, len));
                GlobalUnlock(handle);
            }
        }
        CloseClipboard();
        text
    }
}

/// posix: the clipboard reader tools in preference order (wayland, X11,
/// X11, macOS); the first one present on PATH that exits 0 with
/// non-empty output wins. Each attempt runs under a 5 s deadline
/// (P06): a hung clipboard owner answers None for that attempt, exactly
/// as a spawn failure did under the old unbounded `output()` wait.
#[cfg(unix)]
pub fn read_clipboard() -> Option<String> {
    const ATTEMPTS: [(&str, &[&str]); 4] = [
        ("wl-paste", &["--no-newline"]),
        ("xclip", &["-selection", "clipboard", "-o"]),
        ("xsel", &["--clipboard", "--output"]),
        ("pbpaste", &[]),
    ];
    const HELPER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
    for (program, args) in ATTEMPTS {
        if crate::resolve::which_from_process(program).is_none() {
            continue;
        }
        let arg_vec: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let Some((success, stdout)) =
            crate::exec::output_bounded_real(program, &arg_vec, HELPER_TIMEOUT)
        else {
            continue;
        };
        if !success {
            continue;
        }
        let text = stdout.trim().to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// P46: the length decision the windows read makes - empty answers
    /// None like the unix branch, text and lossy replacements answer
    /// Some.
    #[test]
    fn clipboard_text_answers_none_only_for_an_empty_payload() {
        assert_eq!(clipboard_text(&[]), None);
        assert_eq!(
            clipboard_text(&[u16::from(b'a'), u16::from(b'b')]),
            Some("ab".to_string())
        );
        assert_eq!(
            clipboard_text(&[0xD83D, 0xDE00]),
            Some("\u{1f600}".to_string()),
            "a surrogate pair decodes"
        );
        assert_eq!(
            clipboard_text(&[0xD800]),
            Some("\u{fffd}".to_string()),
            "a lone surrogate is lossy text, not empty"
        );
    }
}
