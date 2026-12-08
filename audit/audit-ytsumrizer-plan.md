# ytsumrizer audit plan - v2.15.0

Scope: the shipped ytsumrizer component at v2.15.0, as recorded in `audit/audit-ytsumrizer-code.md`: `rust-src/cli`, `rust-src/packaging`, `rust-src/tools`, `rust-src/fake-ytdlp`, `install.sh`, `.github/workflows/rust.yml`, `.github/workflows/bundles.yml`, the published Windows zip in `releases/v2.15.0-published`, and the documents named in the code audit.

Basis: the code audit at 7ce3a71. This pass re-read every finding against the source and the published artifact.
The published Windows zip was re-extracted for the artifact checks: `bin/srtstripper.exe` imports `VCRUNTIME140.dll` and `rust-src/tools/pe_imports.py` answers VERDICT FAIL; the published `THIRD-PARTY-NOTICES.md` is 4672 bytes with no yt-dlp asset row; the published `README.md` and the setup's `installer-after.txt` carry the Start Menu removal text, while the repository files carry the corrected text. The tree is frozen; no product code changed in this pass.

Triage: 27 findings. F01 and F02 merge into one runtime-and-gate item, F03 and F04 into one published-text item, and F05, C01 and C03 into one text-correction item. F15 and F07 are rejected. The result is 21 items covering 25 findings. Severity is kept from the code audit.
F24 stays High rather than Critical because the overwrite is confined to the product's own link path and the usual occupant is the product's stale link; a foreign regular file at that path is still lost, so the item stays release-blocking.

Execution order: P01 and P02 first. P01 is release-blocking for the next release and carries the only cross-repo change, a new srtstripper build. P02 is the other High. P03 and P21 land with the next release. P04 through P20 are independent single-commit items. The tree stays frozen until this plan is accepted.

## Items

### P01 - Windows srtstripper runtime and the import gate (High, F01 + F02)

Findings: F01, F02.
Change: Build the Windows srtstripper for x86_64 and aarch64 with the static CRT, cut the next srtstripper release, and pin both exes in `bundles.yml`. Add a PE import assertion on the staged `bin/srtstripper.exe` in both Windows bundle jobs and in the installed-tree proof, with the same `--forbid "vcruntime*.dll" --forbid "msvcp*.dll"` patterns the cli gate uses.
The cli assertion in `rust.yml` stays. Update NFR-1 and FR-20 so the text says where each binary is asserted: the cli at build, both Windows binaries at release. Update the TPN stripper entry and the release notes static-link sentence to the new version and digests.
Files: srt-subtitle-stripper repo: `.cargo/config.toml` (new), the Windows release workflow and its PE check; this repo: `.github/workflows/bundles.yml`, `THIRD-PARTY-NOTICES.md`, `specsheet/01-problem-goals.md` (FR-20), `specsheet/05-data.md` (NFR-1), `RELEASE-NOTES.md` (next release).
Check: `python rust-src/tools/pe_imports.py <new srtstripper.exe> --forbid "vcruntime*.dll" --forbid "msvcp*.dll" --require "kernel32.dll"` answers VERDICT PASS for both builds; the published v1.6.4 x64 exe answers VERDICT FAIL today (10 imports, VCRUNTIME140.dll);
the Windows bundle jobs assert the staged exe and still run `srt_smoke.ps1`; the next published zip's stripper hash equals the pin. Shipping the DLL beside the exe is rejected: it contradicts the no-redistributable promise and adds a Microsoft binary to every Windows bundle.
Risk: the new stripper build changes the bytes and the pinned digests; the stripper's own tests and the bundle smoke fixture cover the strip modes. The static CRT adds a small amount to the exe.
Decision: accepted.

### P02 - install.sh and a foreign link (High, F24)

Findings: F24.
Change: Before removing the target tree, check `$link`: a symlink whose `readlink` starts with `$target/` is the product's own and is replaced; a regular file, a directory or any other symlink stops the install with one line naming the path and rc 1, before `$target` is touched. The uninstall path keeps its existing guard.
Files: `install.sh`.
Check: a scratch HOME with a foreign regular file at `~/.local/bin/ytsumrizer`: `install.sh` exits 1, the file bytes and `~/.local/share/ytsumrizer` are unchanged; a foreign symlink behaves the same; an absent link installs; a link into the target is replaced. The first two cases fail against the current script.
Risk: a foreign link blocks the install until it is removed; that is the report. A user who wants the link replaced deletes it and re-runs.
Decision: accepted.

### P03 - the published v2.15.0 text assets (Medium, F03 + F04)

Findings: F03, F04.
Change: Fix forward. The v2.15.0 assets stay as published. Add a release gate after staging: the staged `THIRD-PARTY-NOTICES.md` carries the five yt-dlp asset rows with their sha256 values, the staged `README.md` carries the Settings > Apps and install-folder removal text and no Start Menu uninstaller sentence, and the staged `installer-after.txt` carries the same removal text. The next release ships those staged files.
Files: `.github/workflows/bundles.yml`; a small check script under `rust-src/tools/` if the inline shell grows.
Check: the same check against the v2.15.0-published zip fails (no yt-dlp row, the Start Menu sentence); the next bundles run passes. The v2.15.0 release page and assets are not edited.
Risk: a wording-tied check is brittle; assert the five digest rows and the removal phrase, not the full prose.
Decision: accepted as fix-forward.

### P04 - the bundled yt-dlp path in the updater (Medium, F08)

Findings: F08.
Change: In `update_yt_dlp`, take the tree updater whenever the resolved binary is the bundled `bin/yt-dlp[.exe]`, whether or not `yt_dlp_path` is set. Compare the resolved path with the bundled path after canonicalization; a user-set path elsewhere keeps the `-U` branch.
Files: `rust-src/cli/src/update.rs`, its unit tests.
Check: a unit test with `yt_dlp_path` set to the bundled path and a fake tree updater: the tree branch runs and the `-U` closure is never called. The unsaved-bundled and foreign-path tests stay. A live menu item 12 with that setting prints the tree update and leaves `_internal` in place.
Risk: a saved symlink or relative path that resolves to the bundled binary now takes the tree update; canonicalization covers it. A deliberate `-U` on the bundled path is no longer possible; that is the failure the tree updater prevents.
Decision: accepted.

### P05 - the daily check stamp on a failed fetch (Medium, F09)

Findings: F09.
Change: Write `auto_update_last_check` for every non-forced check that starts, including one whose fetch fails, so a black-holed network is retried after 86400 s rather than on every menu start. The forced `--update` and item 12 path stays unthrottled.
Files: `rust-src/cli/src/update.rs`, its unit tests.
Check: a unit test with a failing fetch and a fixed clock: the first call returns false and sets the stamp; a second call within the day makes no fetch; a call after 86400 s fetches again. The current code leaves the stamp unwritten on the error and fails the second assertion.
Risk: a transient failure suppresses the next check for a day; that is the documented throttle.
Decision: accepted.

### P06 - absolute templates and the work folder (Medium, F11)

Findings: F11.
Change: In `output_args`, always pass `-P temp:<outdir>/.ytsumrizer-tmp`; pass `-P home:<outdir>` only when the template is relative. The escape cleanup already removes the work folder, so the part files are reachable.
Files: `rust-src/cli/src/args.rs`, its tests; `exec.rs` cleanup unchanged.
Check: an argv test with an absolute template asserts `-P temp` present and `-P home` absent; a live stop with an absolute template in a scratch folder leaves no `.part` at the template path and no work folder. The current argv test fails the new assertion.
Risk: yt-dlp must honor the temp path with an absolute `-o`; the live check proves it. If it does not, the fallback is an escape-side removal of fresh `.part` files at the template path, recorded as the alternative. The work folder name stays reserved.
Decision: accepted.

### P07 - the description rename scope (Medium, F12)

Findings: F12.
Change: Snapshot the `.description` files before the pass and rename only those that are new or whose mtime moved, like the subtitle snapshot. A download snapshots before the media pass; a summary before the subtitle pass; the audio fallback takes its own snapshot. An unrelated `notes.description` in a shared folder is left alone.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a scratch folder with an old `notes.description` and a fresh `video [id].description`: only the fresh one becomes `.txt`; `notes.description` and an existing `notes.txt` are untouched; a fresh description with no existing `.txt` still renames. The current function renames both.
Risk: a description written with a clock behind the snapshot is missed; use the same 2 s slack as the subtitle snapshot.
Decision: accepted.

### P08 - a silent zero-exit stripper (Medium, F16)

Findings: F16.
Change: Treat a zero-exit stripper run with no PASS line as a failure: `run_one` returns an error naming the missing report, and `strip_files` increments only on a non-empty path. `do_summary` then does not set `text_saved`; it reaches the no-text path (the audio question, and the alpha cue when no subtitle file was written).
Files: `rust-src/cli/src/exec/srtstripper.rs`, `rust-src/cli/src/exec.rs`, their tests.
Check: a fake child with rc 0 and empty stdout makes `run_one` an error and `strip_files` return 0; a `do_summary` test with that fake prints the no-text path, not "summary - text saved". The current code counts the run and sets `text_saved`.
Risk: a future stripper that writes the file but omits PASS is treated as a failure; the PASS line is the tool's contract and the shipped 1.6.x prints it.
Decision: accepted.

### P09 - Ctrl+C during the offered-track probe (Medium, F17)

Findings: F17.
Change: Split `OfferProbe::Stopped` into escape and interrupt (or carry a stop kind through `FallbackEnd`). Escape keeps the cleanup, rc 130 and the "stopped by escape" line; Ctrl+C runs the same cleanup, prints the cancelled line and returns -1, matching the download cancel shape.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a unit test with escape true and interrupt false answers 130 and the escape line; the reverse answers -1 and the cancelled line. The current code answers 130 for both.
Risk: the batch and clipboard lists stop on both 130 and -1, so list behavior is unchanged.
Decision: accepted.

### P10 - control characters in a pasted URL (Medium, F18)

Findings: F18.
Change: In `clean_url`, cut the http(s) match at the first control character before the trailing-punctuation trim, so no C0 or DEL byte reaches a painted row or the yt-dlp argv. `split_urls`, `clipboard_grab`, `run_batch` and `batch_row` inherit the cleaned value.
Files: `rust-src/cli/src/args.rs`, its tests.
Check: a unit test with `https://youtu.be/abc` followed by ESC `]52;...` and BEL returns `https://youtu.be/abc`; `split_urls` drops the sequence; `batch_row` output has no ESC. The current `clean_url` keeps the sequence.
Risk: a URL with a raw control character is invalid and already fails at yt-dlp; cutting at the first control keeps the valid prefix and loses only the injected tail. Percent-encoded controls are untouched.
Decision: accepted.

### P11 - stale specification and notes lines (Low, F05 + C01 + C03)

Findings: F05, C01, C03.
Change: Reword the bare-cli sentence in `RELEASE-NOTES.md` and `specsheet/01` to the README's "since v2.1.1" scope. Replace the stale preflight quote in `specsheet/01` with the line the code prints. Remove the "(07 register note)" citation in `specsheet/03` and state the signing fact without an unresolvable target.
Files: `RELEASE-NOTES.md`, `specsheet/01-problem-goals.md`, `specsheet/03-native-decisions.md`.
Check: `git grep -n "No release publishes a bare cli image" -- ':!audit'` returns nothing and the "since v2.1.1" sentence is present; `git grep -n "ready - yt-dlp v" -- ':!audit'` and `git grep -n "07 register note" -- ':!audit'` return nothing. The product docs held all three before this change; the audit records keep them as history.
Risk: none; text only.
Decision: accepted.

### P12 - the printable table pin (Low, C02)

Findings: C02.
Change: Add a crate digest test over `PRINTABLE_RANGES` using the same serialization the generator uses (digest 56fd2191e3fb8c13110e1f8be9c43755aaf81b071b9ad3240145f3ae5c598625), so the table is pinned on every test leg, and change IF-7 to say the Python `--check` runs on the ubuntu leg while the crate digest pins run on all three.
Files: `rust-src/cli/src/printable_table.rs`, `specsheet/04-interfaces.md`.
Check: the new test fails if a range changes; `cargo test` on Windows, Ubuntu and macOS is green; the current `printable_table.rs` has no test module.
Risk: the digest must be over the same bytes the generator hashes; copy the width-table test pattern and the recorded digest.
Decision: accepted.

### P13 - stale updater comments (Low, F10)

Findings: F10.
Change: Correct the comments: item 12 runs `update_all` and item 13 toggles the daily check; the `-U` child's stdout and stderr are null, not inherited. The `update.rs` sentence that names menu item 13 for the forced form is the same error.
Files: `rust-src/cli/src/main.rs`, `rust-src/cli/src/update.rs`.
Check: `git grep -n "menu item 13"` matches only the toggle; build and clippy stay green. The current grep finds the updater comments.
Risk: none; comments only.
Decision: accepted.

### P14 - the saved-file line and a fresh subtitle (Low, F13)

Findings: F13.
Change: Add the subtitle extensions (`.srt`, `.vtt`, `.ass`, `.ssa`) to the skip list in `report_saved`, so a fresh subtitle is never named as the media. Keep the start stamp where it is.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: the newest-file skip test gains a fresh `.srt`; the media is still reported; with only a fresh `.srt`, the line falls back to "saved to <outdir>". The current skip list reports the `.srt`.
Risk: a yt-dlp media file cannot carry those extensions; no legitimate result is hidden.
Decision: accepted.

### P15 - the settings tmp file (Low, F14)

Findings: F14.
Change: Remove `settings.tmp` on a failed write or rename before returning the error; a successful save keeps the rename.
Files: `rust-src/cli/src/config.rs`, its tests.
Check: a test with the target path occupied by a directory makes the rename fail and asserts no `settings.tmp` remains; a normal save still writes `settings.json`. The current code leaves the tmp.
Risk: a failed save still leaves the old `settings.json` in place; the tmp holds only the new render.
Decision: accepted.

### P16 - the HTTP User-Agent (Low, F19)

Findings: F19.
Change: Set `USER_AGENT` to `ytsumrizer` so the release checks and asset downloads stop announcing the old name.
Files: `rust-src/cli/src/net.rs`, its tests.
Check: a unit test pins the constant; the existing request seam answers the new header. The current constant answers `yt-dlp-cli`.
Risk: GitHub accepts any non-empty UA; no compatibility surface.
Decision: accepted.

### P17 - the help lines for --check and --update (Low, F20)

Findings: F20.
Change: Fix the two help lines: `--check` shows the resolved paths and the yt-dlp check result; `--update` updates yt-dlp and the cli. Regenerate the argparse help digest pin with the new text.
Files: `rust-src/cli/src/cli_args.rs`, its help digest test.
Check: `ytsumrizer --help` carries the new lines; the help digest test passes with the regenerated pin; the old digest fails.
Risk: the help digest is a pinned reference; the pin changes with the text, the behavior does not.
Decision: accepted.

### P18 - the selftest got: renderer (Low, F21)

Findings: F21.
Change: `py_opt_str` returns the already-quoted `py_repr_str` value without adding a second pair of quotes.
Files: `rust-src/cli/src/selftest/plumbing.rs`, its tests.
Check: a unit test asserts `py_opt_str(Some("x"))` answers `'x'`; a failing selftest's `got:` line carries one pair of quotes. The current helper answers `''x''`.
Risk: the failure diagnostic only; the pass/fail boolean is separate.
Decision: accepted.

### P19 - the Windows KeyWatch off a tty (Low, F22)

Findings: F22.
Change: Gate the Windows `KeyWatch` on `stdin_is_tty()` like the Unix branch: a non-tty stdin gets an inert watcher, and `escape_hit` returns false without calling `_kbhit`.
Files: `rust-src/cli/src/tty.rs`, its tests.
Check: a unit test through an injected tty flag asserts the inactive watcher never reports escape; a live piped Windows run attached to a console does not consume a key during the download. The current Windows branch is always active.
Risk: a piped Windows run loses the escape stop; the Unix path already behaves this way, and the interactive path is a tty.
Decision: accepted.

### P20 - the release asset host in requirements.md (Low, F23)

Findings: F23.
Change: Add the release asset host to `requirements.md`: `github.com`, `api.github.com` and the asset host GitHub redirects to (`objects.githubusercontent.com`). The firewall note names all three.
Files: `requirements.md`.
Check: the line names the asset host; a live `--update` behind a firewall that allows the three hosts succeeds. The current line names two hosts.
Risk: GitHub can change the redirect host; the text names the observed host and the redirect behavior.
Decision: accepted.

### P21 - the release tag and its notes (Note, F06)

Findings: F06.
Change: For future releases, tag the notes commit rather than the build commit, so the tag tree carries the published notes. The bundle run stays on the build commit; the tag's tree differs only in documentation. The v2.15.0 tag stays at 6c2a9c4 because moving a published tag is worse; the mismatch is recorded as history.
Files: the handoff release recipe; no repository file for the v2.15.0 tag.
Check: for the next tag, `git show vX:RELEASE-NOTES.md` starts with `# ytsumrizer vX`; the published notes asset matches the tag. The same command on v2.15.0 answers the v2.14.1 heading, which is the recorded history.
Risk: the tag no longer sits on the exact build commit; the notes name the build commit and the run id, so the build evidence stays traceable. The release digest test parses HEAD, not the tag.
Decision: accepted.

## Rejected findings

- F15 (Low): the 128-level cap is a deliberate input guard for a product-owned file whose generated depth is 2; a hand-edited deeper unknown key is not a supported settings shape, the refusal is visible and falls back to defaults. Raising the cap moves the boundary and adds parser stack risk; no change.
- F07 (Note): the GUI subsystem is the recorded decision, the cli pipes the stripper's stdout and stderr, and the product is unaffected; no change.

## Closure

| Item | Severity | Findings closed |
|---|---|---|
| P01 | High | F01, F02 |
| P02 | High | F24 |
| P03 | Medium | F03, F04 |
| P04 | Medium | F08 |
| P05 | Medium | F09 |
| P06 | Medium | F11 |
| P07 | Medium | F12 |
| P08 | Medium | F16 |
| P09 | Medium | F17 |
| P10 | Medium | F18 |
| P11 | Low | F05, C01, C03 |
| P12 | Low | C02 |
| P13 | Low | F10 |
| P14 | Low | F13 |
| P15 | Low | F14 |
| P16 | Low | F19 |
| P17 | Low | F20 |
| P18 | Low | F21 |
| P19 | Low | F22 |
| P20 | Low | F23 |
| P21 | Note | F06 |

## Totals

| Severity | Findings | Accepted | Rejected | Accepted IDs | Rejected IDs |
|---|---|---|---|---|---|
| High | 3 | 3 | 0 | F01, F02, F24 | - |
| Medium | 9 | 9 | 0 | F03, F04, F08, F09, F11, F12, F16, F17, F18 | - |
| Low | 13 | 12 | 1 | F05, F10, F13, F14, F19, F20, F21, F22, F23, C01, C02, C03 | F15 |
| Note | 2 | 1 | 1 | F06 | F07 |
| Total | 27 | 25 | 2 | | |

The code audit stays as the record; this plan is the step 4 scope. Every accepted finding maps to exactly one item: F01 and F02 to P01, F03 and F04 to P03, F05, C01 and C03 to P11, and the remaining accepted findings one to one. The two rejected findings carry one line each above.
