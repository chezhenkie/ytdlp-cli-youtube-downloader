# ytsumrizer audit record - v2.16.1 (living)

Status: in progress at Step 4. Frozen inputs: `audit/audit-ytsumrizer-code-v2.16.1.md` and `audit/audit-ytsumrizer-plan-v2.16.1.md` at 5cdb731. This record was opened mid-Step 4 from those inputs; new audits open it at Step 0 and write findings into it directly. Ticks land here per batch with the fix commit; the handoff and other documents point here instead of restating item state. At Step 5 every line stands ticked and the record becomes immutable.

Totals: 107 findings (1 High, 26 Medium, 75 Low, 5 Note): 88 accepted under 77 execution items, 8 recorded risks, 11 rejected. Ticked fixed: P01-P60, P62-P67, P69-P76, P77-P82, P83-P85 (88 findings). Open: 0 accepted findings under 0 items (Step 4 execution complete).

## High (1)

- [x] F42 - Rollback restores ignore their errors, against the "any failure restores" promise - fixed P01 2b4186e

## Medium (26)

- [x] F01 - Converter and stripper subprocesses have no timeout, kill or interrupt check - fixed P02 8851b2e
- [x] F02 - Child pipe/output accumulation is unbounded in bytes - fixed P03 cc43c22
- [x] F03 - Summary success trusts the stripper PASS path without checking the file exists - fixed P04 de8eb3f
- [x] F19 - Remote media title reaches the terminal unsanitized - fixed P05 6b2c031
- [x] F20 - Settings values are painted raw, unlike URLs - fixed P05 6b2c031
- [x] F21 - Clipboard and folder-pick subprocesses have no timeout - fixed P06 eccb4da
- [x] F22 - Closed-pty EOF on the unix raw read becomes a repaint/save spin - fixed P07 9b8f315
- [x] F23 - Settings save: predictable symlink-following tmp, no durability sync, best-effort cleanup - fixed P08 b7eb416
- [x] F24 - The "coerce at one boundary" promise does not cover the argv builders - rejected: the builders are internal (the binary and its tests are the consumers), type-unsafe shapes are already refused (`str_field`, the container match at `args.rs:347-353`), the loaded-settings boundary coerces the five vocabularies (`config.rs:309-336`) and the menu writes only vocabulary values, and a stray string fails visibly at yt-dlp
- [x] F39 - Version-probe output is drained into uncapped buffers - fixed P09 a0465d6
- [x] F40 - Downloads and extraction have no total-size cap - fixed P10 efb1fad
- [x] F41 - Update trust is same-response URL plus digest plus a selftest gate, with no independent signature or host allowlist - rejected: accepted trust model
- [x] F43 - Zip extraction can leave a partial file at the final destination, against the module rule - fixed P11 bfa2cb0
- [x] F54 - The updater selftest gate has no timeout - fixed P12 25d7bea
- [x] F55 - The advertised 186-check total is not enforced - fixed P13 28abfe4
- [x] F68 - Workflow actions are unpinned, one tracks a moving branch - fixed P14 17222cb
- [x] F69 - The Windows installer builder is unpinned - fixed P15 d9a9586
- [x] F70 - No `cargo` invocation uses `--locked` - fixed P16 22f15bb
- [x] F71 - `install.sh` bootstrap and checksum share one trust origin - rejected: accepted trust model, accurately documented
- [x] F72 - `install.sh` extracts the tarball with no member-path validation - rejected: rejected with F71's trust decision
- [x] F73 - `check_release_docs.py` captures digests but never compares them - fixed P17 39927ca
- [x] F74 - macOS postinstall makes the whole tree group-writable and swallows failures - fixed P18 21cc0d7
- [x] F75 - Bundles header promises digest assertion everywhere; windows-arm64 does not assert the GPL texts - fixed P19 a817c5c
- [x] C01 - The skill prerequisite check cannot detect a too-old Linux or macOS install - fixed P20 30e21f3
- [x] C02 - The release notes overstate the Windows PE import gate in the bundle jobs - fixed P21 097a4dc
- [x] C05 - install.sh musl detection selects the musl bundle on a glibc host that carries the ld-musl file - fixed P22 9cb1cee

## Low (75)

- [x] F04 - Terminal sanitisation is inconsistent for externally derived strings - fixed P05 6b2c031
- [x] F05 - Description rename overwrites an existing `.txt` - fixed P23 bbe46bc
- [x] F06 - mdconvert deletes the sibling `.html` before spawning, and discards the spawn error - fixed P24 55ad005
- [x] F07 - Summary copy overwrites through a pre-planted symlink - recorded risk P25, not fixed by decision
- [x] F08 - convertok admits an empty title; delete is check-then-remove - fixed P26 f9aa057
- [x] F09 - Pump threads are abandoned on stop/timeout; post-exit drains can each wait 2 s - fixed P27 2ee2724
- [x] F10 - Fallback retries fire immediately after a 429-class failure, with no backoff - fixed P28 0ab6883
- [x] F11 - Ctrl+C ("cancelled") does not stop the flow the way Escape does - fixed P29 a25794a
- [x] F12 - "Work folder never survives a run" is bypassed by early returns - fixed P30 5ce9b67
- [x] F13 - Subtitle verdict conflates two proofs; 429 classification is a bare substring - fixed P31 d94075b
- [x] F14 - Placeholder alpha is written unconditionally, its error ignored, and "copied" is reported before the copy - fixed P32 0e94af2
- [x] F15 - Probe/pump failures are silently normalised - fixed P33 02fbe0f
- [x] F16 - Platform fallbacks silently degrade - fixed P34 c2f64bb
- [x] F17 - Test fake safety claims rest on a gate outside these files, and its staging panics - rejected: the gate exists at `lib.rs:26` (`#[cfg(test)] pub mod testfake;`), which the step 1 read set missed; the staging unwraps panic inside tests, where a loud failure is the correct outcome, and the env-chosen paths are the fake's test feature
- [x] F25 - Subtitle language entries enter a yt-dlp regex unescaped - recorded risk P35, not fixed by decision
- [x] F26 - Settings parse is quadratic and unbounded - fixed P36 2dfb5ba
- [x] F27 - `negative_number` accepts `-` plus vacuous digit runs - fixed P37 ce5a337
- [x] F28 - A bare scheme is accepted as a URL - fixed P38 6558f03
- [x] F29 - `header_lines` panics on a long version string - recorded risk P39, not fixed by decision
- [x] F30 - Escape mid-action commits earlier mutations; EOF drops them - fixed P40 8fede29
- [x] F31 - Item-7 cursor rewind undercounts multiple verdict lines - fixed P41 0429fac
- [x] F32 - Startup check/save failure aborts the menu before the first prompt - fixed P42 b5fde43
- [x] F33 - `Stage::drop` does not join the animator thread - fixed P43 973444d
- [x] F34 - `ascii_safe` passes ASCII control characters through and has no caller in this set - fixed P05 6b2c031
- [x] F35 - LineEdit backspace assumes width-1 characters; `hold` discards EOF/Escape - fixed P44 30c7f51
- [x] F36 - Windows console write ignores its 64k limit and all errors - recorded risk P45, not fixed by decision
- [x] F37 - Windows clipboard returns `Some("")` for empty text, against its doc, and the file has no tests - fixed P46 2250736
- [x] F44 - Crafted asset name becomes a filesystem path without separator validation - recorded risk P47, not fixed by decision
- [x] F45 - Windows `which` searches the current directory first and accepts script extensions - rejected: deliberate, documented parity
- [x] F46 - Converter lookup walks every ancestor's `resources/` folder - rejected: accepted risk by decision
- [x] F47 - Predictable staging names: `.part` follows symlinks; `mkdtemp` is umask-mode - fixed P48 3b6bf1b
- [x] F48 - Probe timeout/error returns leak the reader threads - fixed P09 a0465d6
- [x] F49 - A missing saved ffmpeg file can make its parent the "ffmpeg dir" - fixed P49 89ea395
- [x] F50 - `pyfs::replace` doc does not match the Windows implementation; embedded NUL truncates - recorded risk P50, not fixed by decision
- [x] F51 - Recursive `rmtree_quiet` can overflow the stack and silently skip non-UTF8 names - fixed P51 bda7070
- [x] F52 - Small/shim-level defects grouped by file - fixed P52 94f6099
- [x] F56 - The 100-run hygiene test passes when its stand-in is missing - fixed P53 328d299+de35f5d
- [x] F57 - Release-digest test silently passes with no artifacts - fixed P54 705fcee
- [x] F58 - Selftest checks that compare code against itself, or assert constants - fixed P55 98ad968
- [x] F59 - Most argv checks are presence/first-match only - fixed P56 6ef4a6b
- [x] F60 - Selftest fidelity gaps (mock gate, platform collapse, non-hermetic sections) - fixed P57 fc1fd74
- [x] F61 - "No settings are read" for `--mdconvert` is false at the seam - fixed P58 369b645
- [x] F62 - `which` memo caches misses for the whole session - fixed P59 369b645
- [x] F63 - Empty `self_path()` propagates unchecked - fixed P60 9161a22
- [x] F64 - Exit-code narrowing `rc as u8` - recorded risk P61, not fixed by decision
- [x] F65 - Fixture panics and debug prints bypass the FAIL report - fixed P62 fc1fd74
- [x] F66 - Dependency trust claim rests on upstream defaults - fixed P63 fa49d53
- [x] F76 - No `persist-credentials: false` on any checkout - fixed P64 f47e191
- [x] F77 - No signing step for shipped installers/binaries in either workflow - rejected: no signing step, as shipped and documented
- [x] F78 - Windows-x64 bundle proof never PE-checks the bundled CLI - fixed P21 097a4dc
- [x] F79 - Linux glibc floor is unchecked and the runner floats - fixed P65 427a8b2
- [x] F80 - Bundle jobs never run fmt/clippy/tests, and dispatch can target any ref - fixed P66 cba8931
- [x] F81 - Musl staticness is proven only for the CLI - fixed P67 f1824a7
- [x] F82 - fake-ytdlp has no path/size confinement (never shipped precondition) - rejected: the fake is a test harness whose env-chosen paths are its feature; it is never shipped (every bundle builds `-p ytsumrizer`, verified in the audit), and confining it would fight the tests that drive it through those variables
- [x] F83 - `install.sh` final link replaces unconditionally, against its header claim - recorded risk P68, not fixed by decision
- [x] F84 - The literal `186 checks, 0 failed` is hardcoded in seven bundle proofs - fixed P13 28abfe4
- [x] F85 - Reinstall swap in `install.sh` is not atomic and its staging has no trap cleanup - fixed P69 dc90b1d
- [x] F86 - `install.sh` input hygiene and stale strings - fixed P70 4b8012a
- [x] F87 - macOS uninstaller deletes the link path without an ownership test - fixed P71 e3fab3d
- [x] F88 - Windows uninstall deletes settings with the tree, unwarned - fixed P72 de3ecb8
- [x] F89 - Installer PATH handling: `REG_EXPAND_SZ` rewrite and expand-var duplicates unhandled - fixed P73 11a7e49
- [x] F90 - fake-ytdlp `-U` ignores copy/rename errors and prints success regardless; argv record breaks on newlines - fixed P74 4db24de
- [x] F91 - `pe_imports.py` can PASS with zero imports - fixed P75 148e939
- [x] F92 - Toolchain/Python pins are duplicated and already inconsistent - fixed P76 f11cd59+f6781f8+ac33dd4
- [x] C03 - FR-16 names the wrong OriginalFilename - fixed P77 fb41598
- [x] C04 - `specsheet/03-native-decisions.md:60` carries two corrupted bytes - fixed P78 62710ad
- [x] C06 - FR-7's "the only interruption is escape" is stale - fixed P29 a25794a
- [x] C07 - The absolute work-folder removal guarantee repeats the F12 bypass - fixed P30 5ce9b67
- [x] C08 - FR-13's bundle enumeration predates the arm64 bundles - fixed P77 fb41598
- [x] C09 - FR-9's fallback order omits the automatic-caption ranks - fixed P77 fb41598
- [x] C10 - The spec's "no bare unwrap" gate is absolute in words and false in code - fixed P79 9e3e59e
- [x] C11 - Two specsheet/02 details no longer match the tree - fixed P79 9e3e59e
- [x] C12 - IF-7 describes a published-bytes re-open step that bundles.yml does not have - fixed P80 8276293
- [x] C13 - requirements.md pins every PE import check to Python 3.14 - fixed P81 0bc4b04
- [x] C14 - README calls audit/ "the closed audit record" while this audit is open in it - fixed P82 8d695c1

## Note (5)

- [x] F18 - Dead/test-only surfaces in shipped code; real process layer untested in-file - rejected: `drop_temp_dir` and `rename_descriptions` are consumed by the packaged selftest (`sections.rs:510,572`), so they are not dead; `interrupt_scope` is load-bearing RAII by the finding's own text; the untested-real-process-layer residue is governed by the accepted selftest items P55-P57 and P62
- [x] F38 - Stale phase headers, placeholder reprs, and a dead consumer-less row - fixed P83 bfae22b+e516255
- [x] F53 - Generated tables and archive fixture builders - fixed P84 c0b526c
- [x] F67 - Stale docs and duplicated helpers in this component - fixed P85 c6b011d+2ffc0e2
- [x] F93 - Orphan asset and comment-only build claims - rejected: `icon.svg` is the documented source asset for `icon.ico` (`build.rs:4,25`); its producing step is the drawing of the `.ico`, not a workflow
