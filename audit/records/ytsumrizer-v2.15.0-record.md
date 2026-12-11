# ytsumrizer audit record - v2.15.0

Scope: the shipped ytsumrizer component at v2.15.0. Frozen plan: `audit/audit-ytsumrizer-plan.md` (21 items, immutable from acceptance). Closed at Step 5 (ca003ea), final document scan c8a94df.
Totals: 27 findings (3 High, 9 Medium, 13 Low, 2 Note): 25 accepted under 21 items, 2 rejected, 0 recorded risks. All closed.

## High

- [x] F01 - Windows srtstripper needs the Visual C++ runtime - fixed P01 f37ddac (srtstripper 1.6.6 static-CRT builds pinned; PE gate on both Windows binaries)
- [x] F02 - The import gate covers the cli only - fixed P01 f37ddac (PE assertion now covers the stripper at staging and install)
- [x] F24 - install.sh overwrites a foreign link at ~/.local/bin/ytsumrizer - fixed P02 4fc4b8b (foreign file or link refuses the install before the target tree is touched)

## Medium

- [x] F03 - The published v2.15.0 THIRD-PARTY-NOTICES lacks the yt-dlp digests - fixed forward P03 fa9fd5d (staged release documents gated; published v2.15.0 assets unchanged)
- [x] F04 - The published v2.15.0 README and setup point at a Start Menu uninstaller - fixed forward P03 fa9fd5d (staged removal text gated)
- [x] F08 - A saved yt_dlp_path that names the bundled payload still runs -U - fixed P04 22dc5f6 (tree updater whenever the resolved binary is the bundled payload)
- [x] F09 - The daily auto-update throttle is not written when the fetch fails - fixed P05 83c2faa (stamp written for every non-forced check that starts)
- [x] F11 - Escape cleanup does not reach partials under an absolute filename template - fixed P06 37c154d (-P temp always; -P home only for relative templates)
- [x] F12 - The description rename touches every .description in the output folder - fixed P07 105aa95 (only fresh snapshot files rename)
- [x] F16 - A zero-output stripper run is counted as text saved - fixed P08 d18d838 (no PASS line is a failed strip)
- [x] F17 - Ctrl+C during the offered-track probe is reported as escape - fixed P09 b896d54 (probe cancel answers rc -1 with the cancelled line)
- [x] F18 - Paste and batch rows print URLs without control-character filtering - fixed P10 da77343 (cut at the first control character)

## Low

- [x] F05 - "No release publishes a bare cli image" is false for v2.0.0 and v2.1.0 - fixed P11 9bd75cd (since-v2.1.1 wording)
- [x] C01 - FR-7's preflight wording is stale - fixed P11 9bd75cd (line the code prints)
- [x] C03 - The "07 register note" citation has no target - fixed P11 9bd75cd (citation removed, signing fact stated plainly)
- [x] C02 - IF-7's width/printable pin scope does not match the workflow - fixed P12 b2db78e (crate digest pin on every leg)
- [x] F10 - Stale comments describe item 13 as the updater and -U as inherited - fixed P13 d91c777 (comments corrected)
- [x] F13 - The saved-file line can name a subtitle as the media - fixed P14 c538272 (subtitle extensions skipped)
- [x] F14 - A failed settings write leaves settings.tmp behind - fixed P15 b588d99 (tmp removed on failure)
- [x] F15 - Settings JSON is capped at 128 nesting levels - rejected (deliberate input guard for a product-owned file; the refusal is visible and falls back to defaults)
- [x] F19 - The HTTP User-Agent still carries the old product name - fixed P16 5d9800c (User-Agent is ytsumrizer)
- [x] F20 - The CLI help text is stale for --check and --update - fixed P17 7bbe32b (help lines corrected, digest regenerated)
- [x] F21 - The selftest's got: renderer double-quotes its values - fixed P18 7f3e345 (one pair of quotes)
- [x] F22 - The Windows KeyWatch is active without a tty - fixed P19 6796a95 (inert watcher off a tty)
- [x] F23 - The network requirement omits the release-asset host - fixed P20 e9b0310 (all three GitHub hosts named)

## Note

- [x] F06 - The v2.15.0 tag and its release notes disagree - accepted P21 (release recipe: tag the notes commit; the v2.15.0 tag stays as history)
- [x] F07 - The shipped stripper is a GUI-subsystem binary - rejected (recorded decision; piped stdio is honored and the product is unaffected)
