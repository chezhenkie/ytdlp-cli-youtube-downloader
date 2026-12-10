# ytsumrizer audit plan - v2.16.1

Scope: the shipped ytsumrizer component at v2.16.1, as recorded in `audit/audit-ytsumrizer-code-v2.16.1.md`: `rust-src/cli`, `rust-src/fake-ytdlp`, `rust-src/packaging`, `rust-src/tools`, `install.sh`, `.github/workflows/rust.yml`, `.github/workflows/bundles.yml`, the published bytes in `releases/v2.16.1-published`, and the documents named in the step 2 cross-check.

Basis: the code audit at `502b15c` (step 1 `dd5f3aa` plus step 2 in `502b15c`; product code unchanged since the build commit `d517d0c`). This pass re-read every finding against the source at `502b15c` and against the audit's own artifact and scratch-run evidence. The tree stays frozen; no product code changed in this pass.

Triage: 107 findings (F01-F93, C01-C14). Eight merges: F04+F19+F20+F34 into one sanitise-before-paint item (one helper fix plus its call sites), F12+C07 (the work-folder guarantee is the document side of the code bypass), F78+C02 (the missing x64 PE gate and the notes sentence that overstates it), F55+F84 (the 186 count enforced in the binary, the literal removed from the bundle proofs), F11+C06 (Ctrl+C stop shape and the FR-7 sentence it stale-dates), F39+F48 (one probe function: uncapped buffers and unjoined reader threads), C03+C08+C09 and C10+C11 (one edit pass each over `specsheet/01` and `specsheet/02`). Eleven findings are rejected with one line each below. F56 is re-ranked from Medium to Low: CI builds the workspace before testing (`rust.yml:38`), so the hygiene test runs there and only the documented local `-p ytsumrizer` gate skips it. Every other severity stands. The result is 85 items covering 96 findings.

Execution order: P01 first; it is the only High and the only release-blocking item. P02-P22 are the Medium items, P23-P82 the Low items (the document corrections P77-P82 sit at the end of the Low range), and P83-P85 the accepted Notes. Items are independent single commits unless an item names its file-neighbours; items touching the same file (`exec.rs`, `bundles.yml`, `install.sh`) land in item order so their checks stay attributable. The tree stays frozen until this plan is accepted.

## Items

### P01 - the updater rollback restores what it promises (High, F42)

Findings: F42.
Change: In the tree updater and `install_cli`, a failed restore of the previous binary returns the failure instead of discarding it (`let _ = pyfs::replace(...)` at `update.rs:647,653,656,664,667` and `:288`). The swap keeps the `.old` image in place on any failure path and reports it; `remove_previous_image` runs only after a verified placement, so a failed restore is never silently deleted on the next start.
Files: `rust-src/cli/src/update.rs`, its tests.
Check: a unit test whose restore rename fails answers failure, leaves the `.old` file on disk and prints the restore error; the success-path tests still pass. The current code discards the restore result and the next start deletes the `.old` silently.
Risk: an update that fails mid-swap now reports failure where it previously reported success with a missing binary; that report is the item.
Decision: accepted.

### P02 - deadlines for the converter and stripper subprocesses (Medium, F01)

Findings: F01.
Change: `mdconvert::run_one` and `srtstripper::run_one` gain the same discipline the media pass has: a generous deadline (converter 300 s, stripper 600 s), the interrupt predicate polled while waiting, and a tree kill on expiry or interrupt. The drained stdout/stderr threads are joined after the kill.
Files: `rust-src/cli/src/exec/mdconvert.rs`, `rust-src/cli/src/exec/srtstripper.rs`, `rust-src/cli/src/exec/run.rs` (shared wait helper if the shapes allow), their tests.
Check: a fake child that sleeps past a shortened test deadline is killed and `run_one` returns an error naming the timeout; a fake that exits normally still returns its PASS/stdout. The current code waits unbounded (`child.wait()` at `mdconvert.rs:72`, `srtstripper.rs:145-148`).
Risk: a legitimately slow strip of a very long subtitle track must stay under 600 s; a timeout there reports failure and the summary takes the no-text path, which is visible, not silent.
Decision: accepted.

### P03 - bounded child output in the download pump and probes (Medium, F02)

Findings: F02.
Change: Cap accumulation at every reader in `exec.rs`: one pumped line is truncated at 64 KiB (the rest of the line is discarded to its newline), the offered-track probe keeps at most 64 KiB of stdout and drains stderr capped, and `read_all` in the stripper/converter helpers reads through a capped reader that keeps the first 1 MiB. The six-line stderr tail cap stays.
Files: `rust-src/cli/src/exec.rs`, `rust-src/cli/src/exec/mdconvert.rs`, `rust-src/cli/src/exec/srtstripper.rs`, their tests.
Check: a reader test fed one 5 MiB single line returns a bounded buffer and a following normal line still parses; a fake stripper spewing 5 MiB of stderr completes with the capped text. The current `read_until` at `exec.rs:428` grows to the newline unbounded.
Risk: truncation can hide a late PASS line behind a spewing child; the cap is far above every legitimate line the tools print, and the verdict paths key on files or PASS lines within it.
Decision: accepted.

### P04 - the summary verdict checks the stripper PASS path exists (Medium, F03)

Findings: F03.
Change: `strip_files` counts a PASS path only when it is an existing regular file; a PASS naming a missing path is a failed strip and the run takes the no-text path. The in-file fake that returns an unwritten PASS path (`exec.rs:2771-2775`) is updated to write its file, and a new case pins the missing-file refusal.
Files: `rust-src/cli/src/exec/srtstripper.rs`, `rust-src/cli/src/exec.rs`, their tests.
Check: a fake stripper printing `PASS:` for a path it never wrote makes `strip_files` return 0 and `do_summary` print the no-text line instead of "summary - text ready". The current code returns the parsed path on rc 0 with no existence check (`srtstripper.rs:158-162`).
Risk: a stripper build that writes the file and omits PASS already fails today (the F16 rule); this adds the symmetric check on the named path.
Decision: accepted.

### P05 - control characters never reach the terminal paint paths (Medium, F04 + F19 + F20 + F34)

Findings: F04, F19, F20, F34.
Change: `ascii_safe` also maps C0/C1 controls and DEL (today ESC/CR/BEL pass through as ASCII, `term.rs:373`). A unicode-preserving sibling strips only control characters and is applied where remote or settings text is painted: the stage title (`tty.rs:1541`, sanitise before `fit_title` so widths stay honest), the settings rows and hints that paint raw values (`ui.rs:316`, `:408`), the pumped progress text before `color_progress` (`exec.rs:448-453`), the stripper PASS path print (`exec.rs:1196`) and the spawn-failure error (`exec.rs:412`). Legitimate non-ASCII titles and folder names keep their characters and widths.
Files: `rust-src/cli/src/term.rs`, `rust-src/cli/src/tty.rs`, `rust-src/cli/src/ui.rs`, `rust-src/cli/src/exec.rs`, their tests.
Check: a title carrying ESC `]52;...` and BEL paints with no ESC byte and one line; a settings value with ESC reaches a menu row stripped; `ascii_safe("\x1b[31m")` answers without ESC. The current title path passes remote bytes through (`fit_title` only cuts width).
Risk: `ascii_safe` has callers across `exec.rs` and `update.rs`; stripping controls there only removes bytes that never belonged in a line. Width pins (the 78/38 help captures) are untouched because no literal help text changes.
Decision: accepted.

### P06 - deadlines for the clipboard and folder-pick subprocesses (Medium, F21)

Findings: F21.
Change: The clipboard grab (`clipboard.rs:73`) and the posix folder dialog (`menu.rs:517`) stop using unbounded `Command::output()`; both run through a spawned child with a 5 s deadline, drained capped, killed on expiry, and answer `None` on timeout exactly as they answer on spawn failure today.
Files: `rust-src/cli/src/clipboard.rs`, `rust-src/cli/src/menu.rs`, their tests or the shared spawn seam in `exec/run.rs` if it fits.
Check: a fake helper that sleeps 60 s makes the grab answer `None` in about 5 s and leaves no child running; a normal helper still returns its text. The current `.output()` waits forever.
Risk: a slow clipboard owner on a loaded machine loses the grab once and the menu continues; the deadline is far above every helper's normal answer time.
Decision: accepted.

### P07 - a closed pty ends the menu instead of spinning it (Medium, F22, reproduce first)

Findings: F22.
Change: First reproduce: drive the unix raw reader over a pty pair, close the master, and confirm the repaint/save spin at `tty.rs:979` (`menu.rs:911-918`). Only on a reproduced spin, change the EOF mapping: a closed input is a distinct outcome that exits the menu loop (one paint, no save) instead of mapping to Escape forever. If the harness cannot reproduce it, this item closes as not reproduced and no code changes.
Files: `rust-src/cli/src/tty.rs`, `rust-src/cli/src/menu.rs`, their tests.
Check: the pty harness test (close master, assert the process exits within a bound with no save) fails on the current code path if the spin reproduces; on a fix it passes and a normal Escape still backs out.
Risk: a transient read EOF mid-session would exit where Escape would back out one level; the exit is the honest answer to a dead terminal.
Decision: accepted, gated on reproduction.

### P08 - the settings save cannot follow a planted tmp symlink (Medium, F23)

Findings: F23.
Change: `config::save` writes through a uniquely named tmp file created with create-new semantics (pid plus counter), so a pre-planted `settings.tmp` symlink is never followed and never blocks the save; the file is `sync_all`-ed before the rename and the parent directory is synced where the platform offers it; a leftover tmp from any failure is removed, and a tmp path that is a directory is reported, not silently left.
Files: `rust-src/cli/src/config.rs`, its tests.
Check: a test that plants `settings.tmp` as a symlink to a sentinel file saves successfully, leaves the sentinel byte-identical and leaves no tmp behind; a save onto a directory target still refuses. The current `fs::write(&tmp, ...)` at `config.rs:560` truncates through the symlink.
Risk: the tmp name changes; nothing outside `save` reads it. Directory sync is unix-only and best-effort elsewhere, matching the rename's existing reach.
Decision: accepted.

### P09 - the version probe reads capped buffers and joins its threads (Medium, F39 + F48)

Findings: F39, F48.
Change: In the probe at `resolve.rs:1328-1353`, both reader threads read through a 64 KiB cap instead of `read_to_end`, and every return path (timeout, `try_wait` error, success) joins or explicitly detaches-with-completion the handles after the tree kill, so no thread outlives the call holding a growing buffer.
Files: `rust-src/cli/src/resolve.rs`, its tests.
Check: a fake binary spewing 5 MiB answers the probe timeout with bounded memory and no lingering threads (the probe test's thread/child assertions); a normal `--version` answer still parses. The current threads at `:1330,1335` accumulate unbounded and the timeout return at `:1345` drops the handles.
Risk: capping at 64 KiB is far above any version banner; the join after a tree kill waits only for pipe closure, which the kill already forces.
Decision: accepted.

### P10 - update downloads and extraction have a byte budget (Medium, F40)

Findings: F40.
Change: `net::file` aborts past a 512 MiB total budget, removes the `.part` file and answers an error naming the budget; extraction refuses when the summed member sizes exceed 2 GiB before writing (zip central directory) or past the same budget while streaming (tar). The budget sits far above the largest current asset (the 63 MiB linux tar) and bounds disk before any digest verdict.
Files: `rust-src/cli/src/net.rs`, `rust-src/cli/src/archive.rs`, `rust-src/cli/src/update.rs`, their tests.
Check: a fake HTTP body larger than a test-scaled budget errors mid-download and leaves no `.part`; a zip whose central directory sums past the budget is refused before extraction. The current write loop at `net.rs:152` and `std::io::copy` at `archive.rs:126` bound duration, not bytes.
Risk: a future legitimate asset above the budget fails with a named error instead of filling the disk; raising the constant is a one-line release decision.
Decision: accepted.

### P11 - zip extraction never writes a partial at the final destination (Medium, F43)

Findings: F43.
Change: `from_zip` honours the module rule its tar path already keeps: each member tees to `<out>.partial` and renames onto the destination only after its full CRC-checked pass; a failed member removes its partial and leaves any previous destination bytes untouched.
Files: `rust-src/cli/src/archive.rs`, its tests.
Check: a zip with an intact central directory but corrupt member data (the case the current halved-zip test cannot reach) leaves a pre-existing destination byte-identical and no partial behind. The current `File::create(out)` at `archive.rs:125` truncates first.
Risk: a `.partial` sibling exists during extraction only; the stage folder cleanup already removes leftovers on the update paths.
Decision: accepted.

### P12 - the updater selftest gate has a deadline (Medium, F54)

Findings: F54.
Change: The staged-binary selftest closure in `main.rs:503-511` runs with a 60 s deadline and a kill on expiry, answering failure (never success) on timeout; the `call` closure at `:512-520` gets the same bound. The gate's meaning is unchanged: exit 0 within the deadline.
Files: `rust-src/cli/src/main.rs`, `rust-src/cli/src/update.rs`, their tests.
Check: a fake staged binary that sleeps past a test-scaled deadline makes the gate answer failure and leaves no child; a real `--selftest` pass still gates green in seconds. The current `.status()` waits forever.
Risk: none for legitimate images; the packaged selftest completes in seconds on every platform in the audit runs.
Decision: accepted.

### P13 - the 186-check total is enforced by the binary, not by seven literal greps (Medium, F55 + F84)

Findings: F55, F84.
Change: `run_selftest` asserts its own count against a single `EXPECTED_CHECKS` constant (186 today) and answers failure on any other total, so a dropped or short-circuited check fails rc instead of reporting a smaller green. The seven bundle proofs drop the hardcoded `"selftest: 186 checks, 0 failed"` literal and assert rc 0 plus `0 failed`; the count now lives in exactly one place.
Files: `rust-src/cli/src/selftest/mod.rs`, `.github/workflows/bundles.yml` (seven proof lines), `rust-src/cli/src/main.rs` if the constant needs exporting.
Check: a test that deletes one check (or a fixture count) makes `--selftest` rc 1; the full run still prints `186 checks, 0 failed` rc 0 on the extracted artifact. Today `run_selftest` derives rc only from `failed > 0` (`mod.rs:70-83`).
Risk: adding or removing a check now requires bumping one constant in the same commit; that coupling is the point, and the bundle proofs stop breaking on legitimate count changes.
Decision: accepted.

### P14 - workflow actions are pinned by commit (Medium, F68)

Findings: F68.
Change: Every `uses:` in `rust.yml` and `bundles.yml` is pinned to the full commit SHA of the release it names today (checkout, setup-python, install-action, upload-artifact, rust-toolchain), with the version tag kept as a trailing comment. `dtolnay/rust-toolchain@master` goes first; it is the only moving-branch pin.
Files: `.github/workflows/rust.yml`, `.github/workflows/bundles.yml`.
Check: `git grep -n "uses:" .github/workflows` shows only 40-hex SHAs; a dispatch of each workflow on the pinned SHAs still installs the same tool versions (the next bundles run is the proof).
Risk: Dependabot-style bumps are manual; a pinned SHA that GitHub later force-moves would fail loudly at checkout, never silently.
Decision: accepted.

### P15 - the Windows installer builder is pinned (Medium, F69)

Findings: F69.
Change: Replace `choco install innosetup` (`bundles.yml:167`) with a version-pinned Inno Setup download asserted against its sha256 before ISCC runs, the same digest discipline every payload already gets. The pinned version is the one whose ISCC produced the published setup.exe behaviour the proofs assert.
Files: `.github/workflows/bundles.yml`.
Check: the windows bundle job asserts the installer digest before staging and the setup proof (install, PATH, uninstall) still passes; a tampered digest fails the job before ISCC runs.
Risk: the direct Inno download must be reachable from the windows runner; if it is not, the fallback recorded in the item is choco with an explicit `--version` plus a post-install ISCC.exe digest assertion against the pin.
Decision: accepted.

### P16 - cargo runs locked in CI (Medium, F70)

Findings: F70.
Change: Every `cargo build/check/clippy/test/audit` invocation in both workflows gains `--locked`, so the committed `Cargo.lock` is the set that builds or the job fails.
Files: `.github/workflows/rust.yml`, `.github/workflows/bundles.yml`.
Check: `git grep -n "cargo " .github/workflows` shows `--locked` on every build-shaped invocation; both workflows stay green on the current lock, and a manifest-only edit without a lock update fails the job.
Risk: none at the current tree; the lock is already in sync (the audit ran the suite green on it).
Decision: accepted.

### P17 - check_release_docs compares the digests it captures (Medium, F73)

Findings: F73.
Change: `check_release_docs.py` parses the five `YTDLP_*_ZIP_SHA256` pins from `bundles.yml` and compares each captured notices digest for equality, and the gate runs in every bundle job that stages the documents, not only windows-x64. A stale or wrong digest in the shipped notices now fails the gate that names it.
Files: `rust-src/tools/check_release_docs.py`, `.github/workflows/bundles.yml`.
Check: a staged tree whose notices carry one altered hex digit answers VERDICT FAIL for that asset (today it passes, `check_release_docs.py:50-53`); the correct staged tree passes in the windows-x64 job and the newly gated jobs.
Risk: parsing `bundles.yml` ties the script to the pin block's spelling; the pin names are stable release facts and the parse failure mode is a loud FAIL, not a pass.
Decision: accepted.

### P18 - the macOS postinstall stops making executables group-writable (Medium, F74)

Findings: F74.
Change: `macos-pkg-postinstall.sh` keeps group-write only where the running user needs it (directories and the `config/` area), leaves every executable (`ytsumrizer`, `bin/*`, the uninstaller) owner-writable only, and lets a failed `chgrp`/`chown` fail the pkg instead of `|| true` swallowing it into a successful install.
Files: `rust-src/packaging/macos-pkg-postinstall.sh`, `.github/workflows/bundles.yml` (the macOS proof's writability assertions if they name the old modes).
Check: the macOS bundle proof still installs, runs the binary, saves settings (the `config/` writability it already checks) and uninstalls; a `find` over the installed tree shows no group-writable regular executable. Today `chmod -R g+w` at `:10` covers `bin/ffmpeg` and `bin/yt-dlp`.
Risk: a second admin user can no longer self-update `yt-dlp -U` into `bin/`; the console owner still can, and that owner is who the tree is chowned to.
Decision: accepted.

### P19 - the windows-arm64 job asserts the GPL text digests it stages (Medium, F75)

Findings: F75.
Change: The windows-arm64 job digest-asserts both GPL texts it copies at `bundles.yml:352`, with the same pinned values (`GPL2_SHA256`, `GPL3_SHA256`) the other jobs assert, so the header promise at `:55-58` holds in every job that stages them.
Files: `.github/workflows/bundles.yml`.
Check: the job fails on a corrupted GPL text before staging and passes on the repository texts; `git grep` shows the assertion beside the copy in all three windows jobs.
Risk: none; the texts and pins already exist in the job.
Decision: accepted.

### P20 - the skill prerequisite check actually detects the version it requires (Medium, C01)

Findings: C01.
Change: `agent-skill/SKILL.md:15` replaces the `--help`/`--copy-to` probe (present since v2.16.0, when only Windows bundles carried the converter) with a check that establishes v2.16.1+: run `ytsumrizer --check`, take the project root it prints, and require the platform converter file under `<root>/resources/` (`foton-md-html-converter-linux-x64`, `-linux-arm64`, `-macos-arm64` by platform; the Windows bundles carried one since v2.16.0 and keep the help probe as a secondary signal). A failed check stops before the interview with the reinstall instruction.
Files: `agent-skill/SKILL.md`.
Check: the prescribed commands against a v2.16.0-shaped tree (converter absent from `resources/`) fail the check; against the v2.16.1-published linux tree listing they pass. Text only; the installed skill copy is refreshed by the user, not by this item.
Risk: none to product code; a false negative costs one reinstall instruction, a false positive is the failure this item removes.
Decision: accepted.

### P21 - the x64 bundle proof PE-checks the cli it ships (Medium, F78 + C02)

Findings: F78, C02.
Change: The windows-x64 zip proof and installer proof assert the staged and installed `ytsumrizer.exe` import tables with `pe_imports.py` (`--forbid "vcruntime*.dll" --forbid "msvcp*.dll" --require "kernel32.dll"`), mirroring the arm64 job at `bundles.yml:384` and the rust workflow build check. The release-notes and NFR-1 sentences then describe a gate that ran; no wording change is needed.
Files: `.github/workflows/bundles.yml`.
Check: the proofs pass on the current build (the audit's scratch run already PASSed the extracted cli: 13 imports, no `vcruntime*`/`msvcp*`) and fail on the deliberately dynamic-CRT control binary the rust workflow builds (`rust.yml:111-118`).
Risk: one more tool call per windows proof; the control-binary proof in `rust.yml` already shows the assertion bites.
Decision: accepted.

### P22 - install.sh picks the glibc bundle on a glibc host that carries the musl loader (Medium, C05)

Findings: C05.
Change: The flavour test at `install.sh:83-86` becomes ordered: an `ldd --version` that names musl selects musl; one that names glibc selects glibc even when `/lib/ld-musl-*.so.1` exists; only when `ldd` answers neither does the loader-file existence test decide. FR-19's sentence in `specsheet/01` is reworded to the ordered rule in the same commit.
Files: `install.sh`, `specsheet/01-problem-goals.md`.
Check: the audit's scratch run is the failing-before case: on the WSL Ubuntu host (GLIBC ldd, ld-musl symlink present) `install.sh --version v2.16.1` in a scratch HOME installs the glibc tar and `--check` finds `yt-dlp`; a musl `ldd` answer still selects the musl tar (unit-covered by stubbing `ldd`/`ls` on PATH in a shell test if the script shape allows, else by the two scratch runs).
Risk: a host whose `ldd` prints neither name falls back to today's loader test, unchanged behaviour.
Decision: accepted.

### P23 - a description rename never overwrites an existing text file (Low, F05)

Findings: F05.
Change: `rename_descriptions` (`exec.rs:259-260`) renames only when the `.txt` destination does not exist; an existing `<title>.txt` keeps its bytes and the fresh `.description` stays beside it.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a folder holding a fresh `video.description` and a pre-existing `video.txt` keeps both byte-identical after the pass, where today the rename clobbers the `.txt`. The existing fresh-only and mtime tests stay green.
Risk: none; the clobbered text was the user's own file.
Decision: accepted.

### P24 - mdconvert surfaces its spawn error and only deletes a regular html (Low, F06)

Findings: F06.
Change: The pre-spawn sibling delete (`exec.rs:1650-1652`) removes only a regular file (never a directory or symlink), and a failed `run_one` start is reported on the run's line (`mdconvert - could not start converter: <error>`) instead of only "no html produced". The delete-before-spawn order itself stands: it is what makes a present html after the run a proof of conversion (FR-26).
Files: `rust-src/cli/src/exec.rs`, `rust-src/cli/src/exec/mdconvert.rs`, their tests.
Check: a directory named `<stem>.html` survives the run untouched with the failure line printed; a missing converter still answers the whole-run not-found line. Today the spawn error from `mdconvert.rs:62` is discarded.
Risk: none; the verdict logic (html present after the run) is unchanged.
Decision: accepted.

### P25 - the summary copy refuses a symlinked destination (Low, F07)

Findings: F07.
Change: `copy_summary_files` (`exec.rs:1266-1272`) refuses a destination that is a symlink (checked with `symlink_metadata` before the copy) and reports the `<copy-to>` failure line with rc 1; a destination that is the source itself keeps its print-without-copy behaviour.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a copy folder holding a symlink named as the destination alpha file pointing at a sentinel outside the folder: the sentinel is unchanged, the run prints the could-not-copy line and records rc 1. Today `std::fs::copy` writes through the link.
Risk: a user who intentionally symlinks into the copy folder copies by hand; the refusal names the destination.
Decision: accepted.

### P26 - convertok rejects the empty title (Low, F08)

Findings: F08.
Change: `convertok_title` (`exec.rs:1705-1712`) re-checks emptiness after stripping the `" - alpha"` suffix, so `" - alpha.txt"` answers no title and deletes nothing. The check-then-remove race on the scanned directory entries is accepted as-is: the entries come from one `read_dir` of the downloads folder and the window needs a writer inside that folder mid-run; no `O_NOFOLLOW` change is made on Windows' `remove_file` semantics.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: `--convertok " - alpha.txt"` against a seeded folder deletes nothing and prints the nothing-to-delete line naming the argument; the existing enumerated-delete tests stay green.
Risk: the race subpart stays open by decision, stated here so it is not re-raised as new.
Decision: accepted in part (empty title); the race is recorded accepted.

### P27 - pump threads finish or are joined on stop paths (Low, F09)

Findings: F09.
Change: After a stop/timeout finish, the pump completion is awaited through the existing channels with the same time bound the post-exit drain uses, once, instead of two sequential 2 s drains that silently substitute empty results (`exec.rs:511-513`), and the stop returns at `:507-508` join through the completion signal before leaving. `probe_offered_tracks` joins its stderr thread on the stop return at `:729-731`.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a fake child that holds its pipe open after the kill (grandchild inherits stdout) makes the run return within the bound with its threads joined; the scripted exactly-once kill tests stay green.
Risk: the bound caps the added wait at the existing 2 s shape; a permanently held pipe still returns on timeout, now without abandoned threads.
Decision: accepted.

### P28 - a rate-limited fallback retry waits before it retries (Low, F10)

Findings: F10.
Change: Between fallback tries at `exec.rs:795-835`, when the last error classifies as rate-limited (429), the walk pauses 1 s in 10 ms slices polling the interrupt predicate and escape, and stops the walk on either. Tries after other failures stay immediate.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a fake first pass answering 429 records one pause before the second spawn and no spawn after an interrupt during the pause; a non-429 failure retries immediately as today.
Risk: one second per rate-limited retry (at most three in a walk); the pause is interruptible, so escape stays instant.
Decision: accepted.

### P29 - Ctrl+C stops the subtitle walk; FR-7 says so (Low, F11 + C06)

Findings: F11, C06.
Change: The cancelled shape stops the flow everywhere escape does: `retry_offered_tracks` checks the interrupt before its probe spawn and between tries (`exec.rs:1030-1041`, `:714-718`), and the summary audio prompt is not shown after a cancelled pass (`:1492-1510`). Escape keeps rc 130 and its line; Ctrl+C keeps rc -1 and "cancelled". FR-7 (`specsheet/01:23`) loses "the only interruption is escape" and names both, matching the KeyWatch-is-escape-only scope.
Files: `rust-src/cli/src/exec.rs`, `specsheet/01-problem-goals.md`, their tests.
Check: a cancelled subtitle pass with a scripted interrupt makes zero fallback spawns and prints no audio prompt; the FR-7 grep for "only interruption is escape" returns nothing. Today the probe spawns before checking interruption.
Risk: batch and list stops already key on both 130 and -1 (FR-26 summary copy rule), so list behaviour is unchanged.
Decision: accepted.

### P30 - every run end removes the work folder, and the guarantee catches up (Low, F12 + C07)

Findings: F12, C07.
Change: The `shape_abort` returns at `exec.rs:987,991,1021-1024,1071-1074,1347-1350,1397-1400,1537-1539` run the same `drop_temp_dir_force` cleanup as the normal ends, so no temp intermediates survive any ending. The unconditional sentences in `README.md:163`, `requirements.md:25` and `specsheet/01` (FR-7 work-folder rule, NFR-3) then hold as written and need no edit.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a run whose settings shape aborts after subtitle intermediates exist leaves no `.ytsumrizer-tmp` in the output folder; the existing cleanup tests stay green. Today those returns skip the removal the claim at `exec.rs:153-157` promises.
Risk: cleanup on an abort path removes the work folder the user might have inspected; the folder is defined scratch space (`.ytsumrizer-tmp`) and every other ending already removes it.
Decision: accepted.

### P31 - the subtitle verdict separates the 429 class and trusts the files (Low, F13)

Findings: F13.
Change: `sub_fail_reason` (`exec.rs:46`) recognises 429 as a token (`HTTP Error 429`, or `429` bounded by non-digits) instead of the bare substring, and the verdict lines key on the files-on-disk count when no outcome codes were scraped: files present print the downloaded-tracks line, while the zero-file "could not download (video kept)" line stands unchanged (v2.15.3 verdict).
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: an error containing `14290` no longer classifies as 429; a pass that wrote one file with empty stdout codes prints the downloaded line and stripping proceeds, instead of "none available". The v2.15.3 pinned verdict cases stay green.
Risk: wording-only for the files-present case; no rc or fallback-walk change (the walk already keys on files).
Decision: accepted.

### P32 - the placeholder alpha is honest about copy and write (Low, F14)

Findings: F14.
Change: `write_no_subs_alpha` (`exec.rs:1241`) answers whether the write landed; the CLI no-text branch copies first and prints `(copied placeholder)` only on copy success, else the could-not-copy line with rc 1 (today the parenthetical prints before the copy at `:1473-1479` and the result is discarded). In the interactive branch the placeholder is removed when the user accepts the audio pass, so no stale "no subtitles available" cue sits beside a successful download.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a copy destination made unwritable prints the could-not-copy line and never the copied parenthetical; an accepted audio run leaves no placeholder alpha. Today both failure shapes pass silently.
Risk: none; rc 1 on a failed placeholder copy is already the branch's rc.
Decision: accepted.

### P33 - probe failures name themselves instead of reading as no tracks (Low, F15)

Findings: F15.
Change: `probe_offered_tracks` distinguishes spawn failure, nonzero exit and empty offers instead of mapping all three to `Missing` (`exec.rs:685-687,714-716,738-742`); the walk ends with one line naming the probe failure. A pump read error is appended to the run's error text instead of breaking silently (`:428-430,469-471`).
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a fake probe binary exiting 3 makes the walk print the probe-failure line and return the pass's verdict, where today it is indistinguishable from "no tracks offered"; a normal empty offer still walks no candidates.
Risk: one new verdict line in a previously silent case; no pinned line changes.
Decision: accepted.

### P34 - extension matching stops caring about case where names are matched (Low, F16, in part)

Findings: F16.
Change: The description-extension tests compare case-insensitively (`exec.rs:282` exact `"description"`, the convertok extension drops and delete-set extensions at `:1724,1735` lowercase-only), so a `.DESCRIPTION`/`.SRT` file from another tool is treated like yt-dlp's lowercase output. The exotic-platform subparts (bare `child.wait()` kill and rc 0 signal death off Windows/Unix at `exec/run.rs:72-75,159-163`) are rejected in the item: the shipped platforms are Windows, Linux and macOS only, and those `cfg` fallbacks are unreachable in every bundle.
Files: `rust-src/cli/src/exec.rs`, its tests.
Check: a fresh `notes.DESCRIPTION` renames like a lowercase one; a `<title>.EN.SRT` in the downloads folder matches the convertok delete set. Today both are missed silently.
Risk: none; yt-dlp's own output is lowercase, so existing flows are byte-identical.
Decision: accepted in part; the platform-fallback subparts are rejected as unreachable.

### P35 - subtitle language entries are escaped before they become a regex (Low, F25)

Findings: F25.
Change: In `sub_lang_patterns` (`args.rs:123-126`), a plain-code entry containing regex metacharacters (`. + | ) ^ $ \` and the refused set's neighbours) is escaped character by character before wrapping, so it matches literally; wildcard entries (`* ? ( [`) keep passing through. The `['en']` character-class behaviour pinned at `args.rs:787-789` changes to a literal and its test is updated.
Files: `rust-src/cli/src/args.rs`, its tests.
Check: an entry `en.` builds a pattern matching `en.` and not `enx`; `en` still builds the scoped `(?-i:en(?:-[A-Z]{2})?)$` the SUBTITLE LANG RULE pins. Today `.` reaches the yt-dlp regex raw.
Risk: settings are user-owned and a metacharacter code was never a real language code; no legitimate entry changes meaning.
Decision: accepted.

### P36 - settings loading is bounded in size and key count (Low, F26)

Findings: F26.
Change: The settings read caps the file at 256 KiB and the parsed key count at 128 (the product writes 18 keys); past either cap the load answers the same visible fallback it answers for a refused shape today, instead of an O(n^2) parse (`settings_json.rs:158`, linear `set` at `config.rs:40-46`) on an unbounded `read_text` (`config.rs:412`). A generated settings file is a few hundred bytes, so no legitimate file approaches the caps.
Files: `rust-src/cli/src/config.rs`, `rust-src/cli/src/settings_json.rs`, their tests.
Check: a 1 MiB settings file with thousands of keys loads (as the fallback) in bounded time with the refusal printed; the 18-key round-trip fixture stays byte-identical.
Risk: a hand-written settings file with more than 128 keys loses its unknown keys at load, which the loader already drops; known keys are 18.
Decision: accepted.

### P37 - negative-number tokens need digits on both sides (Low, F27)

Findings: F27.
Change: `negative_number` (`cli_args.rs:254`) requires a non-empty digit run on each side of the dot, matching the CPython argparse pattern it ports (`-\d+` or `-\d*\.\d+` with digits after the dot), so `-.` and `-1.` classify as unknown arguments instead of URLs.
Files: `rust-src/cli/src/cli_args.rs`, its tests.
Check: token tests pin `-.` and `-1.` as unrecognized (exit 2 argparse form) and `-1`, `-1.5`, `-.5` as positional values. Today `all()` on empty iterators answers true for both empty runs.
Risk: a URL that is exactly `-1.` was never downloadable; argparse parity is the documented contract (`cli_args.rs:7-15`).
Decision: accepted.

### P38 - a bare scheme is not a URL row (Low, F28)

Findings: F28.
Change: The URL predicate behind `split_urls`/`batch_row` (`args.rs:71`, `ui.rs:559-561`) requires a non-empty host after `://` (first character after the scheme is not `/`, whitespace or end), so `https://` alone falls to the error row its comment at `ui.rs:175-176` already describes.
Files: `rust-src/cli/src/args.rs`, `rust-src/cli/src/ui.rs`, their tests.
Check: a batch line holding only `https://` paints the marked error row and spawns nothing; `https://youtu.be/x` still queues. Today the bare scheme is non-empty after trimming and flows to download.
Risk: none; a host-less token cannot download today either, it only fails later and louder.
Decision: accepted.

### P39 - header padding clamps at zero (Low, F29)

Findings: F29.
Change: `header_lines` (`ui.rs:385,391`) clamps the computed pad at 0 the way `menu_line`/`key_row` already do, so an over-long version string paints unpadded instead of attempting a huge allocation.
Files: `rust-src/cli/src/ui.rs`, its tests.
Check: a header line longer than WIDTH renders the full text with no pad and no panic; current-width captures stay byte-identical.
Risk: none; the version is an internal constant today, the clamp removes the only unbounded repeat on the startup path.
Decision: accepted.

### P40 - escaping a follow-up prompt discards the whole submenu change (Low, F30)

Findings: F30.
Change: Items 7, 8 and 10 (`menu.rs:651,675`, `:725,730`, `:748,756`) prompt first and apply after: each computes the follow-up from the answered toggle value, and the toggle plus follow-up value are `config::set` only when the follow-up completes. Escape at the follow-up therefore commits nothing, matching EOF's drop-nothing contract instead of today's commit-on-GoBack split.
Files: `rust-src/cli/src/menu.rs`, its tests.
Check: scripted sessions escaping at the second prompt leave both settings at their prior values with no save written; an answered follow-up applies both as today. The tests that escape only at the first prompt (`:1826-1854`) stay green.
Risk: prompt texts that quote the current value keep quoting the pre-change value, which is what the follow-up is deciding from; item 7's language block derives from the effective (answered) subtitle state, not the stored one.
Decision: accepted.

### P41 - the item-7 cursor rewind counts every verdict line (Low, F31)

Findings: F31.
Change: The rewind at `menu.rs:707` uses `block.len() + said.len() + 1` (the block, each verdict line and the input row) instead of assuming one verdict line, so two-verdict answers (bad code plus nothing-valid) land the cursor on the input row.
Files: `rust-src/cli/src/menu.rs`, its tests.
Check: a scripted two-verdict answer leaves the final cursor position (captured escape sequence) on the input row; the one-verdict capture at `:1671,1694-1706` is unchanged where the counts coincide, updated where it pinned the off-by-one.
Risk: terminal paint only; the printed lines do not change.
Decision: accepted.

### P42 - a startup save failure warns once and still opens the menu (Low, F32)

Findings: F32.
Change: The startup sequence at `menu.rs:868` treats a save refusal (including `SaveError::NotUtf8` over a pre-existing invalid-UTF-8 settings file, `config.rs:549`) as a printed warning line, not a process exit: the menu opens on the loaded-or-default settings, and the next successful change retries the save. A `--selftest`/`--check` path keeps its current refusal behaviour.
Files: `rust-src/cli/src/menu.rs`, `rust-src/cli/src/config.rs`, their tests.
Check: a settings file holding invalid UTF-8 opens the menu with the warning printed once and a later toggle surfaces the save refusal on screen; today every launch exits after one paint.
Risk: in-memory settings past a refused save are not durable; the warning says so at startup and on the failed save, which is strictly more visible than exiting.
Decision: accepted.

### P43 - dropping a stage joins its animator (Low, F33)

Findings: F33.
Change: `Stage::drop` (`tty.rs:1570`) takes the `JoinHandle` and joins it after signalling stop, so no frame can write after the owner moved on; the already-tested `done` path keeps its join.
Files: `rust-src/cli/src/tty.rs`, its tests.
Check: a drop-without-done test asserts the animator thread is finished when `Drop` returns (no late frame in the capture after the drop point). Today the handle is dropped detached.
Risk: `Drop` now waits for one in-flight frame write to finish; frames are small writes to the paint sink and the animator never blocks on the owner.
Decision: accepted.

### P44 - line editing erases by display width and hold propagates escape (Low, F35)

Findings: F35.
Change: Backspace erasure at `tty.rs:433` repeats the erased character's display width (wide characters erase two cells) using the width table the echo path already trusts, and `hold` (`tty.rs:708`) propagates Escape/EOF as the typed read outcome every other menu read returns, instead of discarding it and proceeding.
Files: `rust-src/cli/src/tty.rs`, `rust-src/cli/src/menu.rs` (hold callers), their tests.
Check: a scripted wide-character edit leaves no residue in the capture; Escape during `hold` backs out exactly as Escape during the preceding read does. The ASCII-only edit tests at `:1699-1714` stay green.
Risk: hold callers gain an outcome they must handle; each already handles the same outcome from its main read.
Decision: accepted.

### P45 - Windows console writes are chunked and their failures stop the paint (Low, F36)

Findings: F36.
Change: The Windows console writer (`tty.rs:291-302`) writes in chunks of at most 32,000 UTF-16 units (inside the documented 64k `WriteConsoleW` limit it acknowledges at `:294`) and stops the paint on a failed or short write instead of discarding the result; no other platform's writer changes signature.
Files: `rust-src/cli/src/tty.rs`, its tests.
Check: a paint larger than the chunk bound is emitted in full (captured writes concatenate to the original); a failing writer answers failure to its caller. Today one oversized call can silently truncate.
Risk: none for current paint sizes (the menu is a few KiB); chunking only matters for the oversized case it fixes.
Decision: accepted.

### P46 - the Windows clipboard answers None for empty text, before it tests anything else (Low, F37)

Findings: F37.
Change: The Windows clipboard read (`clipboard.rs:47`) maps a zero-length `CF_UNICODETEXT` payload to `None`, as its doc at `:6-7` and the unix branch at `:79-82` already promise, and the length decision is factored into a pure helper with unit tests covering empty, text and lossy-replacement inputs.
Files: `rust-src/cli/src/clipboard.rs`, its tests.
Check: the helper answers `None` for `""` and `Some` for normal text; a live empty-clipboard paste queues nothing, as the unix path already behaves. Today Windows answers `Some("")`, which downstream reads as a pasted empty URL.
Risk: none; the documented contract wins over the current accident.
Decision: accepted.

### P47 - a crafted asset name cannot become a path (Low, F44)

Findings: F44.
Change: The staged archive name built from the network tag (`update.rs:395`, `py_path_join` at `resolve.rs:1640`) is validated before joining: the asset component must contain no path separator, no `..` segment and match the `ytsumrizer-v<tag>` shape the release naming already fixes; anything else refuses the update before any download.
Files: `rust-src/cli/src/update.rs`, `rust-src/cli/src/resolve.rs`, their tests.
Check: a tag carrying `../` in the derived asset name refuses with no file created outside the stage; the six real asset names still resolve. Today the join retains `..` verbatim.
Risk: publisher trust still governs which asset is offered (P-rejected F41); this only bounds the name's reach inside the filesystem.
Decision: accepted.

### P48 - staging writes refuse a planted symlink (Low, F47)

Findings: F47.
Change: The `.part` sibling in `net::file` (`net.rs:142-143`) is created with create-new semantics under a unique suffix instead of `File::create` on the predictable name, and `pyfs::mkdtemp` (`pyfs.rs:60-67`) creates its directory mode `0o700` on unix. Exclusivity already held; this removes the follow-the-link write and the listable stage.
Files: `rust-src/cli/src/net.rs`, `rust-src/cli/src/pyfs.rs`, their tests.
Check: a pre-planted `.part` symlink to a sentinel leaves the sentinel untouched while the download lands in its own part file; a fresh mkdtemp on unix stats `0700`. Today `File::create(&part)` truncates through the link.
Risk: none; part names are internal and removed on every path after P10's budget abort is added.
Decision: accepted.

### P49 - a missing saved ffmpeg never promotes its parent directory (Low, F49)

Findings: F49.
Change: The saved-path branch of the ffmpeg-dir lookup (`resolve.rs:974-980`) returns the parent only when an ffmpeg executable actually exists in it; a bare saved name whose parent is `.` resolves only when `./ffmpeg[.exe]` is present.
Files: `rust-src/cli/src/resolve.rs`, its tests.
Check: a saved ffmpeg path that does not exist answers no ffmpeg dir (the run states its fallback in preflight), instead of handing `--ffmpeg-location` the parent folder. Today the parent is returned on directory existence alone.
Risk: a user whose saved path points at a folder relying on the old promotion gets the stated no-ffmpeg fallback and fixes the setting; preflight already prints which source won.
Decision: accepted.

### P50 - pyfs::replace says what it does and refuses an interior NUL (Low, F50)

Findings: F50.
Change: The doc at `pyfs.rs:12` describes the Windows `MoveFileExW` implementation (no copy fallback) instead of claiming `std::fs::rename`, and the wide-buffer build at `:27-39` answers an error on an interior NUL instead of silently truncating the path; the unix `rename` already refuses such paths.
Files: `rust-src/cli/src/pyfs.rs`, its tests.
Check: a path with an interior NUL answers `Err` on Windows and unix alike; a normal replace across an existing destination still succeeds. Today the Windows path silently targets the truncated prefix.
Risk: none; no legitimate path carries a NUL.
Decision: accepted.

### P51 - rmtree_quiet walks iteratively over real paths (Low, F51)

Findings: F51.
Change: `rmtree_quiet` (`pyfs.rs:89`) becomes an explicit-stack walk over `PathBuf` entries (no string-lossy round trip, no recursion depth tied to tree depth); its static symlink check at `:80-85` stands, and a name that cannot be represented is skipped with the same quiet result as today.
Files: `rust-src/cli/src/pyfs.rs`, its tests.
Check: a tree nested past the old recursion comfort depth is removed in full; a symlink inside the tree still unlinks without following. The lossy-name case that silently targeted a wrong name today now walks the real entry.
Risk: none; the function's quiet contract (never raises) is unchanged.
Decision: accepted.

### P52 - the shim-level corrections, taken one by one (Low, F52)

Findings: F52.
Change: The grouped small defects are fixed where each is real: the XDG home-file read (`resolve.rs:813`) is capped at 64 KiB; the registry shell-folder reader (`resolve.rs:1433`) requires the value type to be `REG_SZ`/`REG_EXPAND_SZ` before decoding; `net::file` removes its `.part` on error paths (with P48's create-new) and casts content length checked (`net.rs:141`); `pyfs::with_suffix` (`pyfs.rs:114`) appends after trimming a trailing separator (root excepted); a future `auto_update_last_check` stamp is clamped to now so it cannot suppress quiet checks indefinitely (`update.rs:703`). Two subparts are closed without code, stated here: the PCG `below(0)` assertion (`rng.rs:41`) is an internal invariant whose callers pass constants, and the non-unix terminated-probe rc is the same unreachable-platform family rejected in P34.
Files: `rust-src/cli/src/resolve.rs`, `rust-src/cli/src/net.rs`, `rust-src/cli/src/pyfs.rs`, `rust-src/cli/src/update.rs`, their tests.
Check: one test per accepted subpart (capped XDG read answers the fallback on an oversized file; a registry value of the wrong type answers no shell folder; a failed download leaves no `.part`; a trailing-separator `with_suffix` matches the non-separator result; a future stamp triggers a check). The current code answers each wrongly as listed in F52.
Risk: each subpart is a few lines in its own file; the two closed subparts are recorded so they are not re-raised as new.
Decision: accepted in part, as itemised.

### P53 - the 100-run hygiene test builds its stand-in or fails in CI (Low, F56, re-ranked from Medium)

Findings: F56.
Change: When the fake stand-in is missing, the test (`exec_100_runs.rs:80-87`) first builds it (`cargo build -p fake-ytdlp`, honouring `CARGO_TARGET_DIR`) and only then may skip; under CI (`GITHUB_ACTIONS` set) a still-missing stand-in fails the test instead of returning green. The header promise at `:1-6` then holds for the documented local gate too. Re-ranked to Low at triage: the rust workflow already builds the workspace before testing (`rust.yml:38`), so CI was never actually skipping, only the local `-p ytsumrizer` gate was.
Files: `rust-src/cli/tests/exec_100_runs.rs`, `specsheet/06-phases-and-gates.md` (the documented gate command gains `--workspace` where it names `-p ytsumrizer` alone).
Check: with the fake deleted, `cargo test -p ytsumrizer --test exec_100_runs` builds the stand-in and runs all 100 runs; with `GITHUB_ACTIONS=true` and the build forced to fail, the test fails. Today it prints SKIP and returns.
Risk: a nested cargo build inside the test adds seconds when the stand-in is missing; when it exists (the normal CI and workspace flows) nothing changes.
Decision: accepted.

### P54 - the release-digest test checks the notes even when the bytes are absent (Low, F57)

Findings: F57.
Change: `release_digests.rs` keeps its dev-only hash skip (`:113-115`, the local published-bytes gate by design) but always asserts the notes' internal consistency first: every digest row is 64-hex, the row set names exactly the eight release assets, and the size table names the same set. CI then checks something real on every run instead of zero hashes.
Files: `rust-src/cli/tests/release_digests.rs`.
Check: with `releases/` removed the test still fails on a malformed or missing digest row and passes on the shipped notes; with the published files present it hashes as today. Today an absent `releases/` returns after only the row-count assertion at `:109`.
Risk: none; the row and size tables are release facts the notes commit already maintains.
Decision: accepted.

### P55 - selftest checks assert outcomes, not the code's own echo (Low, F58)

Findings: F58.
Change: The tautological checks are rewritten in place, count preserved: the `drop_temp_dir` checks at `sections.rs:592-596` assert the filesystem outcome (folder gone/present) instead of the literal `true`; the item-7 capture check at `:1530-1536` asserts against the renderer's production output captured from a scripted session, not a string the test writes itself; the reference-equality checks at `:887-891,1202-1212` compare against literal expected rows/codes for the pinned cases. The total stays 186 (P13 enforces it).
Files: `rust-src/cli/src/selftest/sections.rs`.
Check: mutating a renderer helper now fails its check (today a joint helper+renderer regression passes); `--selftest` still prints 186 checks, 0 failed.
Risk: literal expectations must be copied from verified production output, not from the helper under test; the audit's scratch runs supply the reference captures.
Decision: accepted.

### P56 - argv checks pin exact argv for the representative modes (Low, F59)

Findings: F59.
Change: For the representative runs (full, audio-only, video-only, subtitles-off, absolute template), the presence/subset assertions at `sections.rs:144-173,393-402` are replaced one-for-one with exact-slice equality against the full expected argv, so duplicated or reordered flags fail. Paired implication checks at `:209-210,217-218,234-240,249-254` are folded into the exact checks they shadow; the total stays 186.
Files: `rust-src/cli/src/selftest/sections.rs`.
Check: a test mutation duplicating `--no-playlist` in `build_args` fails the exact check (today it passes); the unmutated suite prints 186/0.
Risk: expected argv strings are long; they are copied from the current pinned outputs in the same sections, not re-derived.
Decision: accepted.

### P57 - selftest claims match what the mocks prove (Low, F60)

Findings: F60.
Change: The installer-gate check at `sections.rs:1120-1124` is renamed to the property its mock actually proves (refusal on a nonzero gate result), since byte validation cannot be proven by a scripted stand-in; the platform label in `plumbing.rs:217-219` uses `resolve::host_platform()` like production instead of collapsing non-Windows to Linux; `run_selftest` builds its context from `config::defaults()` (`mod.rs:43`, `sections.rs:462-479`) instead of loading the real settings file and filesystem outdir, so the packaged gate is hermetic.
Files: `rust-src/cli/src/selftest/mod.rs`, `rust-src/cli/src/selftest/plumbing.rs`, `rust-src/cli/src/selftest/sections.rs`.
Check: `--selftest` on a host with a deliberately broken real settings file still answers 186/0 from defaults; a macOS-labelled run names macOS in its context. Today the run loads the real config (`mod.rs:43`) and `None` passes vacuously at `sections.rs:464`.
Risk: sections written against loaded-file values must be repointed at the defaults object they actually assert; the count stays 186.
Decision: accepted.

### P58 - "--mdconvert reads no settings" stops being claimed (Low, F61)

Findings: F61.
Change: The doc comment at `main.rs:334` is corrected to the seam's truth: settings load before every non-help dispatch (`main.rs:66`), so mdconvert may print load announcements, but it reads no setting values and writes nothing. Text only; the announcement behaviour is unchanged and now documented.
Files: `rust-src/cli/src/main.rs`.
Check: `git grep -n "No settings are read" rust-src/` returns nothing and the corrected sentence names the load. Behavioural diff is empty (comment only).
Risk: none.
Decision: accepted.

### P59 - a which miss is not memoised for the session (Low, F62)

Findings: F62.
Change: The `which` memo (`main.rs:447-449`) caches hits only; a miss re-resolves next time, so a binary installed by an in-session update is found without a restart. The memo stays shared between downloads and the updater (`:647,702-703`).
Files: `rust-src/cli/src/main.rs`, its tests.
Check: a scripted sequence (miss, then the binary appears, then hit) resolves on the second lookup; today the cached miss answers for the whole session.
Risk: a repeatedly probed missing binary re-scans PATH per download; that scan is the pre-memo behaviour and the downloads are user-paced.
Decision: accepted.

### P60 - an empty self path refuses the update instead of installing onto "" (Low, F63)

Findings: F63.
Change: `self_path()` failures (`main.rs:457-462`) stop propagating as an empty string into the updater: `install_cli` and its callers answer a named error when the resolved target is empty, before any staged selftest runs.
Files: `rust-src/cli/src/main.rs`, `rust-src/cli/src/update.rs`, their tests.
Check: a stubbed canonicalization failure makes the update answer the named error with no rename attempted; the normal selftest and update paths are unchanged. Today `""` flows to `update.rs:264` unchecked.
Risk: none; an empty target could never succeed.
Decision: accepted.

### P61 - exit codes narrow through one clamped conversion (Low, F64)

Findings: F64.
Change: The four `ExitCode::from(rc as u8)` sites (`main.rs:330,363,410,729`) go through one conversion that passes 0-255 through and maps every other producer value (today's -1 family, and any future out-of-range rc) to 255 instead of wrapping to a success-looking 0.
Files: `rust-src/cli/src/main.rs`, its tests.
Check: unit values pin -1->255, 0->0, 1->1, 130->130, 255->255, 256->255 and a large rc->255; the packaged selftest layer still answers only 0/1.
Risk: none for today's producers, whose values are exactly {-1,0,1,130}.
Decision: accepted.

### P62 - selftest fixture failures report as failures, not panics or vanished debug (Low, F65)

Findings: F65.
Change: The `mkdtemp` expects in `plumbing.rs:298,304,316-318` become recorded check failures through the plumbing helpers' existing fail path (count preserved by recording in the check that needed the directory); the `&all[0]` index at `sections.rs:744` answers its check as failed on an empty capture; the leftover `item7-debug`/`act1-debug` eprintlns (`sections.rs:1471-1476,1723-1725`) are deleted, and `py_opt_str` stops double-quoting (`plumbing.rs:247`, with the constant "got" strings at `sections.rs:977-981` passing the real capture).
Files: `rust-src/cli/src/selftest/plumbing.rs`, `rust-src/cli/src/selftest/sections.rs`.
Check: `--selftest` still prints 186/0 on a healthy tree; a forced mkdtemp failure (read-only temp root in a scratch run) finishes with a FAIL count summary instead of a panic backtrace. Today the expects abort the report and the debug prints vanish into the gate's nulled stderr (`main.rs:506`).
Risk: plumbing signature touch is contained to the selftest; the count stays 186 because failures record inside existing checks.
Decision: accepted.

### P63 - the dependency trust claim names what the manifest pins (Low, F66)

Findings: F66.
Change: `rust-src/cli/Cargo.toml:23-26` is made explicit: feature selections for `ureq` and `flate2` are written in the manifest to match the resolved tree (`cargo tree -e features` evidence in the commit), or, where a default feature must stay, the comment is reworded to say the claim rests on the locked version's defaults. Either way the manifest, not upstream's defaults, states the trust surface the comment describes.
Files: `rust-src/cli/Cargo.toml`, `rust-src/Cargo.lock` (only if features change resolution).
Check: `cargo tree -e features -p ytsumrizer` shows the manifest's stated features; `cargo test -p ytsumrizer` stays green in WSL. Today `:34-35` declare both crates with no feature selection beside an absolute claim.
Risk: narrowing features can drop a backend the net/archive code needs; the item's check is the full suite plus a `--check` run, and the comment-only fallback is recorded if resolution fights back.
Decision: accepted.

### P64 - checkouts do not leave credentials on disk (Low, F76)

Findings: F76.
Change: Every `actions/checkout@v4` step in both workflows gains `persist-credentials: false`; the top-level `contents: read` permissions stay.
Files: `.github/workflows/rust.yml`, `.github/workflows/bundles.yml`.
Check: `git grep -n "persist-credentials" .github/workflows` counts every checkout (no bare checkout remains); the next runs of both workflows pass checkout unchanged.
Risk: none; no step reads the persisted credential (payloads come from pinned release URLs, not git).
Decision: accepted.

### P65 - the Linux glibc floor is pinned and asserted (Low, F79)

Findings: F79.
Change: The glibc Linux jobs move from floating `ubuntu-latest` to `ubuntu-24.04` (the arm jobs' existing pin) and assert the built cli's maximum glibc symbol version (`objdump -T` ceiling at or below the 24.04 glibc), so the floor can only move by a deliberate pin change; the support floor is stated beside the pin in the workflow header.
Files: `.github/workflows/bundles.yml`.
Check: the linux jobs pass the ceiling assertion on the current build; a build linked against a newer glibc symbol fails the job before staging. Today `ubuntu-latest` at `:418` (and repeats) can raise the floor silently.
Risk: the ceiling assertion must tolerate the objdump output shape on the runner; it fails loudly, never silently, if the shape changes.
Decision: accepted.

### P66 - a bundle dispatch must name a commit the rust workflow passed (Low, F80)

Findings: F80.
Change: `bundles.yml` gains a first gate job (job-level `permissions: actions: read, contents: read`) that queries the rust workflow's runs for `head_sha == github.sha` and fails unless a completed run concluded success, before any bundle job builds. This closes the dispatch-any-ref hole (`bundles.yml:59-60,110`) without duplicating the rust job set.
Files: `.github/workflows/bundles.yml`.
Check: dispatching on the current green SHA passes the gate job within a minute; dispatching on a commit with no successful rust run (a scratch branch commit) fails at the gate with no artifacts. Today a bundle can be assembled from a commit fmt/clippy/test never passed.
Risk: the gate reads the Actions API with the job token; a GitHub API hiccup fails the dispatch loudly and a re-dispatch is the remedy.
Decision: accepted.

### P67 - musl staticness is proven for every shipped binary (Low, F81)

Findings: F81.
Change: The musl jobs extend the `file` static assertion (today cli only, `bundles.yml:669-671` and the arm64 repeat) to `bin/srtstripper` and the platform converter, matching the "static converter" claim at `:631`.
Files: `.github/workflows/bundles.yml`.
Check: both musl jobs fail on a glibc-dynamic stripper/converter (control: the glibc build's `file` line) and pass on the pinned static builds; the existing smoke runs stay.
Risk: `file` output wording varies by runner image; the assertion greps the same `statically linked|static-pie` alternatives the cli check already trusts.
Decision: accepted.

### P68 - install.sh re-tests link ownership at the moment it links (Low, F83)

Findings: F83.
Change: Immediately before the final link (`install.sh:170`), the script re-runs the ownership test from `:101-108` and links with plain `ln -s` after removing only a verified-own link, so a foreign file planted between the early check and the link is refused instead of replaced by `ln -sf`.
Files: `install.sh`.
Check: a scratch-HOME run with a foreign file planted at the link path after the early check (simulated by a stubbed slow download or a pre-planted file with the early check bypassed in a copied script) exits rc 1 with the foreign file byte-identical; a normal install links as today. The header claim at `:18-19` then holds at the link moment, not only at check time.
Risk: the re-test-to-link window shrinks to two adjacent commands; a writer racing inside it needs write access to `~/.local/bin` while the install runs, recorded here as the accepted residue.
Decision: accepted.

### P69 - the install.sh tree swap is interrupt-safe and self-cleaning (Low, F85)

Findings: F85.
Change: The reinstall swap (`install.sh:160-168`) stages under a `mktemp -d` tree with a trap removing staging on every exit path, and swaps by renaming the old tree aside, moving the new tree in, then deleting the aside copy (restoring it if the move-in fails), replacing today's `rm -rf "$target"` then `mv` window where an interrupt loses the previous install.
Files: `install.sh`.
Check: a scratch-HOME reinstall killed mid-swap (stubbed `mv` failing once) leaves the previous tree installed and no staging behind; a normal reinstall and the settings-preservation check (`:163-166`) stay green.
Risk: `mktemp -d` availability is already assumed by the script's tool checks; the aside-rename stays on the same filesystem as the target (same parent), so no cross-device copy sneaks in.
Decision: accepted.

### P70 - install.sh validates its version input and drops stale examples (Low, F86)

Findings: F86.
Change: The `--version` value (`install.sh:110-113`) must be `latest` or match `v<digits>.<digits>.<digits>` before it is interpolated into a URL (`:118`); the example strings still naming `v2.15.0` (`:7,50`) become the placeholder form `vX.Y.Z` so they cannot go stale again; the installed-binary check at `:157` tests executability (`-x`), not mere existence.
Files: `install.sh`.
Check: `--version 'v../../etc'` and `--version 'v1;rm'` die before any network call; `--version v2.16.1` installs as today in a scratch HOME; a non-executable payload file fails the shape check. Today any `v*` string reaches the URL.
Risk: none; every real release tag matches the pinned shape.
Decision: accepted.

### P71 - the macOS uninstaller proves the link is the product's before deleting it (Low, F87)

Findings: F87.
Change: `uninstall-macos.sh` (`:10`) applies the same ownership test as `install.sh:66-69` before `rm -f /usr/local/bin/ytsumrizer`: the link is removed only when its target sits under `/usr/local/ytsumrizer`; otherwise it is left and named. Receipt-removal failure (`:12`) prints a line instead of vanishing under `|| true` (the uninstall still succeeds; the residue is named).
Files: `rust-src/packaging/uninstall-macos.sh`.
Check: with a foreign file at the link path the uninstaller leaves it and says so; with the product's own link it removes tree, link and receipt as today (verified by the macOS bundle proof's uninstall assertions where they cover the link, plus a shell-level stub run of the script's test).
Risk: none; a foreign occupant at a root-owned path is the user's to remove by hand, and the script now says where.
Decision: accepted.

### P72 - uninstalling warns that settings die with the tree (Low, F88)

Findings: F88.
Change: `installer-after.txt` gains one sentence that uninstalling removes the settings file in the install folder (`config/settings.json`) along with the program, and the macOS uninstaller prints the same sentence before it deletes the tree (`uninstall-macos.sh:11`). Behaviour is unchanged (delete-with-tree, already acknowledged at `windows-installer.iss:65-66`); the warning is the fix.
Files: `rust-src/packaging/installer-after.txt`, `rust-src/packaging/uninstall-macos.sh`.
Check: `git grep -n "settings" rust-src/packaging/installer-after.txt` finds the sentence; the setup proof's removal-text assertions stay green (P17's gate reads the same phrase family).
Risk: none; text only.
Decision: accepted.

### P73 - the installer PATH handling recognises the expanded entry (Low, F89)

Findings: F89.
Change: `NormalizeEntry` (`windows-installer.iss:70-88`) also compares the expanded form (`%LOCALAPPDATA%\Programs\ytsumrizer`) when testing a PATH entry against `{app}`, so an existing expand-var entry is not duplicated by the `REG_EXPAND_SZ` rewrite at `:134,145`; the bundles proof seeds an expand-var duplicate beside the current absolute one (`bundles.yml:195-196`).
Files: `rust-src/packaging/windows-installer.iss`, `.github/workflows/bundles.yml`.
Check: the setup proof with a seeded `%LOCALAPPDATA%`-form entry installs to exactly one PATH entry and uninstalls clean; today's absolute-duplicate proof stays green.
Risk: Inno string handling for the expansion is literal comparison only (no environment expansion at install time), so the check is one more string form, not a semantic change.
Decision: accepted.

### P74 - the fake yt-dlp reports its own failures (Low, F90)

Findings: F90.
Change: `fake-ytdlp`'s `-U` path propagates its copy/rename errors (`main.rs:81-83`) and prints the up-to-date wording only on success; the argv record (`:247-250`) escapes embedded newlines so the one-argument-per-line format at `:14-16` survives newline-bearing arguments.
Files: `rust-src/fake-ytdlp/src/main.rs`, its tests if any.
Check: a fake `-U` whose copy target is unwritable exits nonzero without the success wording; an argument containing a newline round-trips as one escaped record. Today both pass silently.
Risk: none; the fake is test-only and its consumers key on the success wording.
Decision: accepted.

### P75 - pe_imports fails on a PE with no imports to show (Low, F91)

Findings: F91.
Change: The verdict at `pe_imports.py:103` answers FAIL when the parsed import list is empty (the `<2` data-directory and RVA-0 returns at `:41-45` included), so a zero-import PASS becomes impossible; every production caller already passes `--require kernel32.dll`, whose patterns the empty list fails today only when a pattern is given.
Files: `rust-src/tools/pe_imports.py`.
Check: a header-only synthetic PE (or a truncated import directory fixture) answers VERDICT FAIL with the empty-imports reason; the published windows exes still PASS under their production `--require`/`--forbid` patterns, and the rust workflow's dynamic-CRT control still FAILs on its forbidden pattern.
Risk: a diagnostics-only invocation on an import-less PE now fails where it passed vacuously; that vacuity is the finding.
Decision: accepted.

### P76 - the toolchain pin lives in one file (Low, F92)

Findings: F92.
Change: The eleven hardcoded `toolchain: 1.98.0` action inputs (`rust.yml:30,84,136`; `bundles.yml:107,311,424,523,622,702,782`) and the `rustup target add --toolchain 1.98.0` at `rust.yml:45` are dropped, letting `rust-toolchain.toml` (1.98.0) drive every leg including the musl cross-check; the bundle jobs' Python 3.13 pin stays (it runs only `pe_imports.py`) with a comment saying so, since C13 corrects the document sentence that claimed otherwise.
Files: `.github/workflows/rust.yml`, `.github/workflows/bundles.yml`, `rust-src/rust-toolchain.toml` (unchanged).
Check: `git grep -n "1.98.0" .github/workflows` returns nothing; both workflows' next runs build with 1.98.0 from the toolchain file (the run logs name the resolved rustc version).
Risk: if the action's no-input default ever stopped reading the toolchain file, legs would float to the runner default and fail the version-named log check loudly, never silently.
Decision: accepted.

### P77 - specsheet/01 names the right filename, bundles and fallback ranks (Low, C03 + C08 + C09)

Findings: C03, C08, C09.
Change: One pass over `specsheet/01-problem-goals.md`: FR-16 (`:55`) names OriginalFilename `ytsumrizer.exe` as `build.rs:23` sets it; FR-13 (`:39`) enumerates all six cli-bearing bundles `release_asset` names (`update.rs:119-129`); FR-9 (`:27`) inserts the automatic-caption ranks (video-language auto at 4, already-tried keys at 5-6, other auto at 7 when no language answered, `exec.rs:655-665`) between "other native" and "already tried". The matching enumeration in `specsheet/02-architecture.md:38` is corrected in the same commit.
Files: `specsheet/01-problem-goals.md`, `specsheet/02-architecture.md`.
Check: `git grep` finds `ytsumrizer.exe` in FR-16, all six asset names in FR-13, and the rank-4 clause in FR-9; the three stale strings are gone. Text only.
Risk: none.
Decision: accepted.

### P78 - the two corrupted bytes in specsheet/03 (Low, C04)

Findings: C04.
Change: Line 60 of `specsheet/03-native-decisions.md` is repaired: the BEL byte where the text requires the `a` key and the lone CR where it requires `` `render_lines` `` are replaced with the intended characters, restoring the v2.14.0 record's sentence.
Files: `specsheet/03-native-decisions.md`.
Check: a byte scan of the file finds no control byte and no lone CR outside CRLF; the repaired sentence reads grammatically against its context. Text only.
Risk: none; the surrounding record is history and stays history.
Decision: accepted.

### P79 - specsheet/02 describes the formats and runners the tree has (Low, C10 + C11)

Findings: C10, C11.
Change: One pass over `specsheet/02-architecture.md`: the "no bare unwrap" gate at `:24` is scoped to what the tree holds (production paths are Result-shaped; the guarded invariant sites at `help.rs:359`, `config.rs:144-145,301` and the selftest archive fixtures at `archive.rs:245-292` are named exceptions, not violations); the capability table at `:19` adds `.tar.gz` to the archive formats `extract_member` reads (`archive.rs:40,168-173`); the macOS build line at `:32` reads `macos-15`, as both workflows pin it.
Files: `specsheet/02-architecture.md`.
Check: `git grep -n "no bare unwrap" specsheet/` finds only the scoped sentence; `tar.xz`-only and `macos-latest` strings are gone from the file. Text only.
Risk: none; no code site changes, and the named exceptions are the sites F53/P84 and F65/P62 already govern.
Decision: accepted.

### P80 - IF-7 describes the staged-tree proof bundles.yml runs (Low, C12)

Findings: C12.
Change: `specsheet/04-interfaces.md:22` loses the published-bytes re-open step (no such step exists; the jobs expand and assert the freshly built `dist/` files, e.g. `bundles.yml:258-290`) and states the staged-tree assertion that runs. The verified remainder of IF-7 (the at-least-100 `_internal` count assertions at `:841,864`) stands.
Files: `specsheet/04-interfaces.md`.
Check: `git grep -n "re-opens the published" specsheet/` returns nothing; the paragraph names the staged `dist/` tree. Text only.
Risk: none.
Decision: accepted.

### P81 - requirements.md names each workflow's Python (Low, C13)

Findings: C13.
Change: `requirements.md:51` is reworded per workflow: the rust workflow runs its width and PE checks on Python 3.14/3.14.4 (`rust.yml:47-56,85-87`); the bundle jobs run their PE checks on Python 3.13 (`bundles.yml:102-104,306-308`), which P76 now documents in the workflow itself.
Files: `requirements.md`.
Check: the sentence names both versions against their workflows; `git grep -n "3.14" requirements.md` shows the scoped claim. Text only.
Risk: none.
Decision: accepted.

### P82 - README stops calling the audit folder closed while an audit is open in it (Low, C14)

Findings: C14.
Change: `README.md:189` gives the folder's purpose without the closed/open claim ("the audit record: process manual, code audits and triage plans"), which stays true in every audit state.
Files: `README.md`.
Check: the stale sentence is gone and the folder description matches its current content (this audit's step 1-2 document and this plan). Text only; `check_release_docs.py` reads other README phrases and stays green.
Risk: none.
Decision: accepted.

### P83 - dead and placeholder surfaces in the UI layer (Note, F38)

Findings: F38.
Change: `menu_summary` (`ui.rs:231`, verified caller-free repo-wide) is deleted with its stale phase header at `ui.rs:3`; the playlist doc at `args.rs:283-285` is corrected to the code (Bool accepted at `:296`); `py_repr` (`config.rs:108-119`) renders `Arr`/`Obj` values recursively instead of the `"[]"`/`"{}"` placeholders and escapes backslash and quote in `Str`. The `config.rs:292` coerce-boundary comment is reworded in the same commit to the scope P-rejected F24 records (load/menu vocabularies own the coercion; the builders refuse type-unsafe shapes and leave string values to yt-dlp's visible refusal).
Files: `rust-src/cli/src/ui.rs`, `rust-src/cli/src/args.rs`, `rust-src/cli/src/config.rs`, their tests.
Check: `git grep -n "menu_summary" rust-src/` returns nothing; a `py_repr` test pins `[1, 'a']` and an escaped quote; the suite and `--selftest` (186 via P13) stay green.
Risk: `py_repr` feeds selftest `got:` diagnostics and one coercion path; the recursive rendering is diagnostic-shaped and pinned by the new tests before it lands.
Decision: accepted.

### P84 - generated tables carry a sortedness proof (Note, F53)

Findings: F53.
Change: Unit tests assert the invariants the consumers assume: `PRINTABLE_RANGES` (`printable_table.rs:1-7`) and the width ranges (`width_table.rs:1-7`, consumed by `term::is_wide`'s binary search) are sorted and disjoint, as their generators emit them. The archive fixture builders with `unwrap()` (`archive.rs:236-265`, packaged-selftest-only) stay as they are; their governance is the scoped wording in P79.
Files: `rust-src/cli/src/printable_table.rs`, `rust-src/cli/src/width_table.rs`, their tests.
Check: a deliberately unsorted range in a test fixture fails the invariant test; the shipped tables pass. Today only a length/serialization digest pins them (`term.rs:708-721`).
Risk: none; test-only.
Decision: accepted.

### P85 - stale phase comments in main and lib (Note, F67)

Findings: F67.
Change: Text only: the `main.rs:5-7` phase-9 inertness argument is rewritten to the current state (a phase-9 selftest exists and gates the updater, P12); the `lib.rs:3-7` retired-oracle description and its eight-module list are corrected to the declared module set. The duplicated `now`/`shell_folders` helpers (`main.rs:521-526,754-764` vs `selftest/plumbing.rs:33-53`) are explicitly not merged: the selftest's independence from the helpers it checks is the property F58 exists to protect, and a shared function would reintroduce the tautology. The `build.rs` observations (resource embed is `cfg(windows)`-gated by target, which cross-builds satisfy; the `".0"` version fallback needs an env var cargo always sets) are closed as no-change in this item's decision.
Files: `rust-src/cli/src/main.rs`, `rust-src/cli/src/lib.rs`.
Check: `git grep` finds neither the phase-9 inertness claim nor the eight-module list; the build and selftest stay green (comment-only diff).
Risk: none.
Decision: accepted (comments); the deduplication and build.rs subparts are rejected as recorded here.

## Rejected findings

- F17 (Low): the gate exists at `lib.rs:26` (`#[cfg(test)] pub mod testfake;`), which the step 1 read set missed; the staging unwraps panic inside tests, where a loud failure is the correct outcome, and the env-chosen paths are the fake's test feature. No change.
- F18 (Note): `drop_temp_dir` and `rename_descriptions` are consumed by the packaged selftest (`sections.rs:510,572`), so they are not dead; `interrupt_scope` is load-bearing RAII by the finding's own text; the untested-real-process-layer residue is governed by the accepted selftest items P55-P57 and P62. No change.
- F24 (Medium): the builders are internal (the binary and its tests are the consumers), type-unsafe shapes are already refused (`str_field`, the container match at `args.rs:347-353`), the loaded-settings boundary coerces the five vocabularies (`config.rs:309-336`) and the menu writes only vocabulary values, and a stray string fails visibly at yt-dlp. The one false part, the comment's scope, is corrected in P83. No code change.
- F41 (Medium): accepted trust model. TLS to the GitHub API plus the same-response digest binds the bytes to the release answer, and the selftest gate (P12) bounds a hung image; a signature scheme needs key infrastructure this product does not hold, and a compromised publisher answer already controls the release channel install.sh trusts. Recorded as accepted risk; P47 bounds the asset name's filesystem reach separately.
- F45 (Low): deliberate, documented parity. `which` ports CPython `shutil.which` including the Windows cwd candidate and the default PATHEXT (`resolve.rs:627-629,649,660`), pinned by its tests; the bundled `bin/` payloads resolve before any PATH lookup, and script extensions are not executable through `Command` on Windows. No change.
- F46 (Low): accepted risk by decision. The bundled `resources/` beside the exe is checked first and ships in every bundle; the ancestor walk only matters when it is missing, and it is load-bearing for running a dev build from the repo tree. A writable ancestor is a local-write precondition on top of a missing bundled payload. No change.
- F71 (Medium): accepted trust model, accurately documented. The header at `install.sh:15-16` already states that the checksum detects corruption from the same release channel; there is no independent origin for a script served from `main`, and anchoring one is the signing infrastructure rejected with F41. No change.
- F72 (Medium): rejected with F71's trust decision. The digest check runs before unpack (`install.sh:146-147` vs `:150`), so a tarball reaching extraction is the digest-verified release asset; member-path validation in portable shell varies across GNU/BSD/busybox tar and protects against an asset that already carries trusted executables. No change.
- F77 (Low): no signing step, as shipped and documented. The product holds no code-signing or Apple developer certificate, the pkg is documented unsigned (`Open Anyway` on first open), and inventing a signing identity is release infrastructure outside a code fix. Recorded as accepted risk.
- F82 (Low): the fake is a test harness whose env-chosen paths are its feature; it is never shipped (every bundle builds `-p ytsumrizer`, verified in the audit), and confining it would fight the tests that drive it through those variables. No change.
- F93 (Note): `icon.svg` is the documented source asset for `icon.ico` (`build.rs:4,25`); its producing step is the drawing of the `.ico`, not a workflow. The `--portable`/`--lean` flags are documented compat, answered with a deprecation line (`install.sh:45-47`). The build-profile shrink comment is an in-file estimate, not a user-facing guarantee. No change.

## Closure

| Item | Severity | Findings closed |
|---|---|---|
| P01 | High | F42 |
| P02 | Medium | F01 |
| P03 | Medium | F02 |
| P04 | Medium | F03 |
| P05 | Medium | F04, F19, F20, F34 |
| P06 | Medium | F21 |
| P07 | Medium | F22 |
| P08 | Medium | F23 |
| P09 | Medium | F39, F48 |
| P10 | Medium | F40 |
| P11 | Medium | F43 |
| P12 | Medium | F54 |
| P13 | Medium | F55, F84 |
| P14 | Medium | F68 |
| P15 | Medium | F69 |
| P16 | Medium | F70 |
| P17 | Medium | F73 |
| P18 | Medium | F74 |
| P19 | Medium | F75 |
| P20 | Medium | C01 |
| P21 | Medium | F78, C02 |
| P22 | Medium | C05 |
| P23 | Low | F05 |
| P24 | Low | F06 |
| P25 | Low | F07 |
| P26 | Low | F08 |
| P27 | Low | F09 |
| P28 | Low | F10 |
| P29 | Low | F11, C06 |
| P30 | Low | F12, C07 |
| P31 | Low | F13 |
| P32 | Low | F14 |
| P33 | Low | F15 |
| P34 | Low | F16 |
| P35 | Low | F25 |
| P36 | Low | F26 |
| P37 | Low | F27 |
| P38 | Low | F28 |
| P39 | Low | F29 |
| P40 | Low | F30 |
| P41 | Low | F31 |
| P42 | Low | F32 |
| P43 | Low | F33 |
| P44 | Low | F35 |
| P45 | Low | F36 |
| P46 | Low | F37 |
| P47 | Low | F44 |
| P48 | Low | F47 |
| P49 | Low | F49 |
| P50 | Low | F50 |
| P51 | Low | F51 |
| P52 | Low | F52 |
| P53 | Low | F56 |
| P54 | Low | F57 |
| P55 | Low | F58 |
| P56 | Low | F59 |
| P57 | Low | F60 |
| P58 | Low | F61 |
| P59 | Low | F62 |
| P60 | Low | F63 |
| P61 | Low | F64 |
| P62 | Low | F65 |
| P63 | Low | F66 |
| P64 | Low | F76 |
| P65 | Low | F79 |
| P66 | Low | F80 |
| P67 | Low | F81 |
| P68 | Low | F83 |
| P69 | Low | F85 |
| P70 | Low | F86 |
| P71 | Low | F87 |
| P72 | Low | F88 |
| P73 | Low | F89 |
| P74 | Low | F90 |
| P75 | Low | F91 |
| P76 | Low | F92 |
| P77 | Low | C03, C08, C09 |
| P78 | Low | C04 |
| P79 | Low | C10, C11 |
| P80 | Low | C12 |
| P81 | Low | C13 |
| P82 | Low | C14 |
| P83 | Note | F38 |
| P84 | Note | F53 |
| P85 | Note | F67 |

## Totals

| Severity (triage) | Findings | Accepted | Rejected | Accepted IDs | Rejected IDs |
|---|---|---|---|---|---|
| High | 1 | 1 | 0 | F42 | - |
| Medium | 26 | 22 | 4 | F01, F02, F03, F19, F20, F21, F22, F23, F39, F40, F43, F54, F55, F68, F69, F70, F73, F74, F75, C01, C02, C05 | F24, F41, F71, F72 |
| Low | 75 | 70 | 5 | F04, F05, F06, F07, F08, F09, F10, F11, F12, F13, F14, F15, F16, F25, F26, F27, F28, F29, F30, F31, F32, F33, F34, F35, F36, F37, F44, F47, F48, F49, F50, F51, F52, F56, F57, F58, F59, F60, F61, F62, F63, F64, F65, F66, F76, F78, F79, F80, F81, F83, F84, F85, F86, F87, F88, F89, F90, F91, F92, C03, C04, C06, C07, C08, C09, C10, C11, C12, C13, C14 | F17, F45, F46, F77, F82 |
| Note | 5 | 3 | 2 | F38, F53, F67 | F18, F93 |
| Total | 107 | 96 | 11 | | |

Triage severities differ from the code audit's totals (Critical 0, High 1, Medium 27, Low 74, Note 5) by exactly one move: F56 from Medium to Low (P53). The audit document stays as the record; this plan is the step 4 scope. Every accepted finding maps to exactly one item as the closure table shows, and the eleven rejected findings carry one line each above.

