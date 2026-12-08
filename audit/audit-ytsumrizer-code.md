# ytsumrizer code audit - v2.15.0

Scope: the shipped ytsumrizer component at v2.15.0 - `rust-src/cli` (source, tests, packaging, tools), `rust-src/fake-ytdlp`, `install.sh`, `.github/workflows/rust.yml`, `.github/workflows/bundles.yml`, and the published Windows zip in `releases/v2.15.0-published`. Documents for the cross-check: `README.md`, `requirements.md`, `CHANGELOG.md`, `RELEASE-NOTES.md`, `THIRD-PARTY-NOTICES.md`, `specsheet/00` through `specsheet/06`.

Excluded: the screenshots and the process-flow diagram (`resources/screenshot ytsumrizer.png`, `resources/archify flow ytsumrizer.png`, `docs/flow.html`, `docs/flow.workflow.json`), and live downloads.

Method: this pass combined the code read and the document cross-check. The step 1 code-only isolation was not preserved; every finding below is grounded in a file line or a command output. Product code was not modified. The published Windows zip was extracted to a scratch folder for the artifact checks and the scratch folder was removed after the checks.

## Artifact check

The published Windows zip `releases/v2.15.0-published/ytsumrizer-v2.15.0-windows.zip` was extracted and checked with `rust-src/tools/pe_imports.py`, the packaged selftest and `--check`.

| item | value |
|---|---|
| ytsumrizer.exe sha256 | ee337e0f6b187c4ee9db4369326c3ac4341979ac108a03293208a50a0f82ce6c |
| ytsumrizer.exe PE | PE32+, subsystem 3 (console), 13 imports, no vcruntime or msvcp entry |
| bin/srtstripper.exe sha256 | 8cd030d4db776e3db1ca16bb286c1eeaecc71dd99c4ddb162331b0d68cb14cbb |
| bin/srtstripper.exe PE | PE32+, subsystem 2 (GUI), 10 imports, including VCRUNTIME140.dll |
| bin/_internal/VCRUNTIME140.dll | present |
| bin/VCRUNTIME140.dll | absent |
| `--selftest` | 186 checks, 0 failed, rc 0 |
| `--check` | 7 lines: platform, project root, yt-dlp binary, yt-dlp check, ffmpeg dir, output folder, settings file (exists=False) |

## Findings

### Release artifacts and text

#### F01 - Windows srtstripper needs the Visual C++ runtime (High)
`bin/srtstripper.exe` imports `VCRUNTIME140.dll` and the `api-ms-win-crt-*` set; the bundle carries `VCRUNTIME140.dll` under `bin/_internal/`, not beside the stripper, so it is not on the stripper's search path. On a host without the Visual C++ runtime the stripper cannot start, so the summary strip fails and `do_summary` falls back to the audio question.
`requirements.md:18`, `RELEASE-NOTES.md:21` and `RELEASE-NOTES.md:55` say the Windows binaries need no redistributable and are statically linked. Verified on the published v2.15.0 zip: stripper sha256 8cd030d4..., import `VCRUNTIME140.dll`; `bin/_internal/VCRUNTIME140.dll` present, `bin/VCRUNTIME140.dll` absent.

#### F02 - The import gate covers the cli only (High)
The only PE import assertions in the release path run on `ytsumrizer.exe`: `rust.yml:110` on the built cli and `bundles.yml:333` on the extracted arm64 cli. No job asserts `bin/srtstripper.exe`. `specsheet/05-data.md:57` (NFR-1) says the PE import table is free of vcruntime and msvcp and is asserted at build and at release; `requirements.md:18` extends the promise to both Windows binaries. The gate that should have caught F01 cannot see the stripper.

#### F03 - The published v2.15.0 THIRD-PARTY-NOTICES lacks the yt-dlp digests (Medium)
`RELEASE-NOTES.md:28` says THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The published v2.15.0 notices file (4672 bytes) has no `yt-dlp_win.zip`, `yt-dlp_linux.zip` or other yt-dlp asset row; the repository file has them at `THIRD-PARTY-NOTICES.md:26-36`, fixed after the build commit. The published asset does not meet its own claim.

#### F04 - The published v2.15.0 README and setup point at a Start Menu uninstaller (Medium)
The published zip's `README.md:56` says to remove the program "with the Start Menu uninstaller"; `rust-src/packaging/windows-installer.iss:57-59` creates only the Start Menu app shortcut and the optional desktop shortcut. The uninstaller is registered in Settings > Apps and sits at `unins000.exe` in the install folder. The setup carries the same old `installer-after.txt:9` text. The repository text is corrected; the published v2.15.0 assets are not.

#### F05 - "No release publishes a bare cli image" is false for v2.0.0 and v2.1.0 (Low)
`RELEASE-NOTES.md:43` and `specsheet/01-problem-goals.md:60` state the absolute version. `specsheet/06-phases-and-gates.md:16` records updater images in the v2.0.0 release (3958784 bytes Windows, 4926960 bytes Linux), and `specsheet/06-phases-and-gates.md:32` records their removal at v2.1.1. The absolute sentence is false; the README already uses the corrected "since v2.1.1" wording.

#### F06 - The v2.15.0 tag and its release notes disagree (Note)
`git rev-parse v2.15.0` answers 6c2a9c4. `git show v2.15.0:RELEASE-NOTES.md` starts `# ytdlp cli v2.14.1`; `git show HEAD:RELEASE-NOTES.md` starts `# ytsumrizer v2.15.0`. The published notes asset matches HEAD (step 0 record, `audit/step0-notes.md:74`). A rebuild from the tag would ship the old notes. This is a release-process risk, not a code defect.

#### F07 - The shipped stripper is a GUI-subsystem binary (Note)
`bin/srtstripper.exe` is PE32+ subsystem 2 (GUI), not console. `specsheet/03-native-decisions.md:35` records the choice: piped stdout is honored and no console window appears. The cli starts it with piped stdio (`exec/srtstripper.rs:121-157`), so the product is unaffected; a direct terminal run prints nothing. Not a defect.

### Updater

#### F08 - A saved yt_dlp_path that names the bundled payload still runs `-U` (Medium)
`update.rs:456-459` skips the tree updater whenever `yt_dlp_path` is truthy. If the saved value is the bundled `bin/yt-dlp[.exe]` path, the run goes to `<binary> -U`. The spec's own rationale at `specsheet/01-problem-goals.md:38` says `-U` on a onedir build replaces the launcher with a onefile image and orphans `_internal`; that is the failure the tree updater exists to prevent. The guard tests whether the key is set, not whether the file is the bundled payload.

#### F09 - The daily auto-update throttle is not written when the fetch fails (Medium)
`update.rs:689-714` reads `auto_update_last_check`, skips within 86400 seconds, then only writes the new stamp after `fetch_cli` returns Ok. A black-holed network returns Err and leaves the stamp untouched, so every menu start retries the check and pays `CHECK_TIMEOUT` (6 seconds, `net.rs:35`). `specsheet/01-problem-goals.md:45` says the check "throttles to one check per 86400 s"; offline starts do not.

#### F10 - Stale comments describe item 13 as the updater and `-U` as inherited (Low)
`main.rs:4`, `main.rs:305` and `main.rs:530` say menu item 13 runs `update_all`; `menu.rs:788-797` runs the injected updater from item 12, and `menu.rs:799-818` makes item 13 the auto-update toggle. `update.rs:59-60` says the `-U` child runs with inherited stdio; `main.rs:343-351` sets stdout and stderr to null, and `specsheet/06-phases-and-gates.md:34` records that `-U` output is suppressed. The behaviour is intended; the comments are not.

### Download and file handling

#### F11 - Escape cleanup does not reach partials written under an absolute filename template (Medium)
`README.md:31` says escape during a download removes the partial files. `args.rs:241-248` skips both `-P` entries when the template is absolute, so yt-dlp writes its `.part` files at the template path, not in `<outdir>/.ytsumrizer-tmp`. `exec.rs:226-241` cleans only the work folder under the resolved output directory. A stopped download with an absolute template leaves its partial file behind; a later run can resume from it.

#### F12 - The description rename touches every `*.description` in the output folder (Medium)
`exec.rs:252-266` renames every file whose extension is `description` in the output folder, not only files the current run wrote. The call sites are `exec.rs:1082-1084`, `exec.rs:1290` and `exec.rs:1416`. If the output folder is a shared folder, an unrelated `notes.description` becomes `notes.txt`; when a `notes.txt` already exists, the rename replaces it. A download or summary therefore modifies or overwrites files it did not create.

#### F13 - The saved-file line can name a subtitle as the media (Low)
`exec.rs:887-906` reports the newest fresh file, skipping only `description` and `txt` (`exec.rs:888`). The media start is stamped at `exec.rs:1055`; the subtitle pass runs before it and its files can be within the 2-second slack at `exec.rs:888`. If the media pass exits 0 without writing a file (yt-dlp reports the target already downloaded), the newest fresh file can be the subtitle, and the line reads `done - video.en.srt (0MB)`.

#### F14 - A failed settings write leaves `settings.tmp` behind (Low)
`config.rs:557-559` writes `settings.tmp` and renames it over the target. If the write or the rename fails, the tmp file stays next to `settings.json`; no path removes it. The next successful save truncates it, so the residue is bounded, but a crash or a permission failure leaves a second settings file on disk.

#### F15 - Settings JSON is capped at 128 nesting levels (Low)
`settings_json.rs:34` sets `MAX_DEPTH = 128` and `settings_json.rs:88-90` refuses deeper nesting. Python's `json` decoder handles deeper documents; a settings file with a deeply nested unknown key is declared unreadable and the defaults are used. The user sees the "settings unreadable" message, so this is not silent, but valid user JSON is rejected.

### Subtitles and summary

#### F16 - A zero-output stripper run is counted as text saved (Medium)
`srtstripper.rs:147-157` returns `Ok(pass_line_path(&stdout))` for any zero exit; `pass_line_path` (`srtstripper.rs:95-103`) returns an empty string when the tool printed no `PASS:` line. `exec.rs:1134-1145` treats that `Ok("")` as a success, prints the input path as the result and increments `written`.
`exec.rs:1305-1309` then sets `text_saved = true` from the count, so `do_summary` prints "summary - text saved" and "summary - text ready" without a stripped text file, and skips the audio question and the alpha cue. The shipped srtstripper 1.6.4 prints PASS, so the defect needs a zero-exit run that stays silent.

#### F17 - Ctrl+C during the offered-track probe is reported as escape (Medium)
`exec.rs:673-687` maps both `watch.escape_hit()` and `(rt.interrupted)()` to `OfferProbe::Stopped`. The callers at `exec.rs:1006-1009` and `exec.rs:1271-1274` turn that into rc 130 and the line "stopped by escape". A Ctrl+C during the probe is therefore reported as an escape; the Ctrl+C cancel shape is rc -1 and "cancelled" everywhere else (`exec.rs:468-477`, `exec.rs:1357-1361`).

### Menu, terminal and network surface

#### F18 - Paste and batch rows print URLs without control-character filtering (Medium)
`clipboard_grab` prints the URL after the `url i of n` prefix (`menu.rs:199-209`), `run_batch` prints the cleaned URL (`menu.rs:356-369`), and `ui::batch_row` returns `head + &url` (`ui.rs:177-184`). `clean_url` only trims trailing punctuation (`args.rs:51`); `split_urls` splits on comma, newline and whitespace (`args.rs:63-73`); neither removes ESC (0x1b) or the rest of the C0 range.
The clipboard is untrusted text, so a copied URL can carry CSI or OSC sequences into the terminal (screen changes, title changes, clipboard writes via OSC 52). No `ascii_safe` or control filter is applied to these rows.

#### F19 - The HTTP User-Agent still carries the old product name (Low)
`net.rs:29` sets `USER_AGENT = "yt-dlp-cli"`. Every release check and asset download announces the pre-rename name to GitHub. The repository, binary and install paths were renamed to ytsumrizer; the wire identity was not.

#### F20 - The CLI help text is stale for `--check` and `--update` (Low)
`cli_args.rs:142` says `--check` shows "resolved paths/versions"; the run prints the paths and the yt-dlp check result, with no version (artifact check above). `cli_args.rs:150` says `--update` updates "the yt-dlp binary in place"; `update.rs:790-796` runs both the yt-dlp half and the cli self-update. The `--check` claim was corrected in the README; the shipped help text was not.

#### F21 - The selftest's `got:` renderer double-quotes its values (Low)
`selftest/plumbing.rs:228-233` wraps `py_repr_str(s)` in another pair of single quotes; `pytext.rs:25-59` already returns the quoted representation. A failing check therefore prints `got: ''value''`. The pass/fail decision uses the separate boolean, so only the failure diagnostic is wrong.

#### F22 - The Windows KeyWatch is active without a tty (Low)
`tty.rs:1105-1122` returns an inert watcher on Unix when stdin is not a tty, but the Windows branch has no such gate. `exec/run.rs:264` creates the real watcher for every run, so a piped Windows run attached to a console still calls `_kbhit` and consumes a key. The Unix behaviour and the menu's tty checks are the contrast; the Windows path can swallow console input during a non-interactive run.

#### F23 - The network requirement omits the release-asset host (Low)
`requirements.md:30` says the updater reaches `github.com` and `api.github.com`. The API answer's `browser_download_url` (`update.rs:238-245`) points at the release download, which GitHub redirects to a separate asset host; `net.rs:130-171` follows the redirect. A firewall that allows only the two named hosts blocks the asset download while the check succeeds.

### Install script

#### F24 - `install.sh` overwrites a foreign link at `~/.local/bin/ytsumrizer` (High)
`install.sh:155` runs `ln -sf "$target/ytsumrizer" "$link"` unconditionally. A pre-existing symlink or file at `$link` is replaced. The uninstall path is careful - `install.sh:63-67` removes the link only when `readlink` starts with `$target/` - so the rule "a foreign link is never removed" holds on removal but not on install. The file or link at the destination is lost with no prompt and no backup.

### Document cross-check

#### C01 - FR-7's preflight wording is stale (Low)
`specsheet/01-problem-goals.md:23` says the grouped preflight stage freezes "ready - yt-dlp v<version>, ffmpeg found". `exec.rs:874-881` prints "yt-dlp, ytsumrizer, ffmpeg are all present", or the no-ffmpeg variants; no yt-dlp version is printed. The spec line predates the no-dates rule.

#### C02 - IF-7's width/printable pin scope does not match the workflow (Low)
`specsheet/04-interfaces.md:22` says the width and printable table pins run on windows/ubuntu/macos. `rust.yml:47-56` runs the Python table checks only when `runner.os == 'Linux'`, and `specsheet/06-phases-and-gates.md:46` says the pins moved to the ubuntu leg. The width table also has a crate digest test (`term.rs:709-721`); `printable_table.rs` has no crate digest test, so `PRINTABLE_RANGES` is not pinned on Windows or macOS.

#### C03 - The "07 register note" citation has no target (Low)
`specsheet/03-native-decisions.md:29` cites "(07 register note)". `specsheet/` holds only 00 through 06. The note is either external or was never written; the citation cannot be resolved in the repository.

## Claims checked and matching

- The settings schema has 18 keys and no media type (`config.rs:55-79`); unknown keys are dropped on load and the file is saved through a tmp rename (`config.rs:441-561`).
- The menu rows, labels and colours match FR-2, FR-17, FR-22 and FR-23 (`ui.rs:30-135`, `ui.rs:234-352`); the box width is 64 and the four key rows sit above row 1.
- The packaged selftest answers 186 checks, 0 failed, rc 0, and `--check` prints the seven resolved fields with `exists=False` on a fresh extract (artifact check).
- The subtitle matcher keeps the `(?-i:...)` scope (`args.rs:112-130`), partial subtitle files are kept (`exec.rs:1028-1052`), and the offered-track walk has the documented order and the four-try cap (`exec.rs:589-632`).
- The summary prompt accepts y/yes/on/1, treats every other answer and EOF as no, and returns 1; escape returns 130 and Ctrl+C returns -1 at the prompt (`exec.rs:1152-1156`, `exec.rs:1345-1375`).
- The Windows installer is per-user, writes the PATH entry from `[Code]`, creates only the app and desktop shortcuts and removes the PATH entry on uninstall (`windows-installer.iss:29-67`, `:121-158`).
- The macOS postinstall hands the tree to the console user, the uninstaller removes the tree, the link and the receipt, and the pkg identifier is `com.github.chezhenkie.ytsumrizer` (`macos-pkg-postinstall.sh:8-16`, `uninstall-macos.sh:5-13`).
- `install.sh` resolves the Linux tar row from the release notes, requires exactly one digest row, verifies sha256 and preserves `config/settings.json` on re-install (`install.sh:100-153`).
- The release asset names in `release_asset`, `ytdlp_tree_asset` and `install.sh` match the eight products and the nine-asset page; the payload digests in `bundles.yml` match `THIRD-PARTY-NOTICES.md`.
- The suite of 233 lib tests (231 passed, 2 ignored) and the three integration suites are recorded by step 0 and the v2.15.0 CI runs; the source suite was not re-run in this pass.

## Totals

| Severity | Count | IDs |
|---|---|---|
| High | 3 | F01, F02, F24 |
| Medium | 9 | F03, F04, F08, F09, F11, F12, F16, F17, F18 |
| Low | 13 | F05, F10, F13, F14, F15, F19, F20, F21, F22, F23, C01, C02, C03 |
| Note | 2 | F06, F07 |
| Total | 27 | |

## Limits of this pass

- No live download was run. Network behaviour is read from code and the loopback tests; the updater and subtitle paths were not exercised against YouTube or GitHub.
- The Windows setup and the macOS pkg were not re-installed here, and the Linux and macOS artifacts were not executed here. Step 0 and the v2.15.0 CI runs carry that evidence.
- The source test suite was not re-run in this pass; the packaged selftest and the recorded CI/test counts stand.
- The screenshots and the process-flow diagram are excluded by scope.
- The combined pass did not preserve the step 1 code-only isolation; the findings are evidence-based, not a blind first read.
