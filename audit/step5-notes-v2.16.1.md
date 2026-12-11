# Step 5 - ytsumrizer v2.16.1 post-audit document and workspace check

Scope: the shipped product at HEAD (4d446d7) after the P01 through P85 work - rust-src/, install.sh, .github/workflows, README.md, requirements.md, THIRD-PARTY-NOTICES.md, CHANGELOG.md, RELEASE-NOTES.md, specsheet/00-06, agent-skill/SKILL.md, docs/index.html, the packaging texts, and the nine published v2.16.1 assets. Product code was not changed in this step; the one correction is the specsheet/02 guarded-site cites (9791b50).

Excluded, carried from the step 0 scope: the screenshots and the process-flow diagram (resources/screenshot ytsumrizer.png, resources/archify flow ytsumrizer.png, docs/flow.html, docs/flow.workflow.json) are not audited here. Their staged hashes were recorded only to pin the published bytes. specsheet/03 and the G10 evidence rows in specsheet/06 are dated history and were read as history, not as current claims.

## State verified

- HEAD 4d446d7 on main equals origin/main before this step; working tree clean except the untracked owner plan file PLAN-ytsumrizer-agent-skill.md, which stays.
- rust.yml run 48764692450 on 4d446d7 is green (six jobs: test windows, test ubuntu, test macos-15, windows release and PE import assertions, linux release builds, dependency audit). The older run 48762962710 on 84e8691 failed only at test macos-15 cancelled with no runner; the head run above supersedes it. bundles.yml run 48761486439 on de35f5d is green (seven jobs); no bundle was dispatched for HEAD, so the P83-P85 code changes after that run carry no bundle proof yet - the next release dispatch runs the bundle proofs on its own head.
- Local suite in WSL at HEAD (cargo test -p ytsumrizer --locked, CARGO_TARGET_DIR=/home/user1linux/ytdlp-target): 332 lib tests run, 330 passed and 2 ignored; the bin suite passes 4 tests, the three integration suites (exec_100_runs, release_digests, settings_roundtrip) pass 1 test each, doc-tests 0. cargo and rustc read 1.98.0 from rust-toolchain.toml.
- Latest release: v2.16.1, name "ytsumrizer v2.16.1", not draft, not prerelease, target main; nine assets. Tag v2.16.1 is lightweight on 477b954, the notes commit. The nine assets in releases/v2.16.1-published hash-match their RELEASE-NOTES.md rows (the eight products) and their GitHub api digests and sizes:

| asset | bytes | sha256 prefix |
|---|---|---|
| ytsumrizer-v2.16.1-windows.zip | 43433998 | 81efb69a |
| ytsumrizer-v2.16.1-windows-setup.exe | 35273287 | b268268b |
| ytsumrizer-v2.16.1-windows-arm64.zip | 46597152 | 452142d4 |
| ytsumrizer-v2.16.1-linux.tar.gz | 63388876 | 5518c161 |
| ytsumrizer-v2.16.1-linux-arm64.tar.gz | 61602320 | 7b047df6 |
| ytsumrizer-v2.16.1-linux-musl.tar.gz | 3395534 | b1b4f80d |
| ytsumrizer-v2.16.1-linux-arm64-musl.tar.gz | 3120856 | c1ff4b6c |
| ytsumrizer-v2.16.1-macos-arm64.pkg | 71396273 | 5f532902 |
| RELEASE-NOTES.md | 7214 | 5ee3e31d |

The published notes asset is byte-equal to HEAD RELEASE-NOTES.md. Cargo.toml reads 2.16.1; both Cargo.lock workspace entries (ytsumrizer, fake-ytdlp) read 2.16.1; CHANGELOG.md's top chapter is 2.16.1.

## Record reconciliation

- audit/records/ytsumrizer-v2.16.1-record.md stands at 107 ticked lines and 0 open lines: High 1, Medium 26, Low 75, Note 5, matching its section headers. 88 findings are fixed under P01-P85 minus the eight recorded risks (P25, P35, P39, P45, P47, P50, P61, P68), 8 recorded risks carry their lines, 11 are rejected with one line each: 88 + 8 + 11 = 107.
- Every fix hash named in the record (93 references, counting group commits) resolves in git history, and each named commit's subject carries its P id. The fixed P set is exactly P01-P85 minus the eight recorded risks.
- The plan totals reconcile to the same numbers (audit-ytsumrizer-plan-v2.16.1.md Totals: 107 findings, 88 fixed, 8 recorded risks, 11 rejected).

## Artifact checks

- Windows zip: 155 members, 139 `_internal` files, both images and the x64 converter in resources/; README.md 4321d34f, screenshot 30b77113 and flow image 08871478 (the build-commit files). Payload pins equal: ffmpeg 4044b392, srtstripper 721929f7, converter 5e1d3418 (the tracked resources/ file hashes to the same 5e1d3418... full pin). The extracted exe answers --selftest 186/0 rc 0, --check rc 0 with yt-dlp check ok and settings exists=False on the fresh extract (no config/ lands), --help lists -s/--copy-to, -md/--mdconvert and --convertok, and it converted a fixture markdown through --mdconvert (html beside it, rc 0). FileVersion 2.16.1.0, ProductName and FileDescription ytsumrizer, OriginalFilename ytsumrizer.exe. PE gate PASS on the cli (13 imports) and on bin/srtstripper.exe (3 imports), no vcruntime or msvcp entry.
- Windows arm64 zip: 151 members, 135 `_internal` files, both images and the arm64 converter (508c6069, no x64 converter), srtstripper 71ef1151, the x64 ffmpeg 4044b392. The arm64 binaries were not executed on this x86_64 host; the arm runner proof in bundles run 48544250415 stands.
- Linux tar: 190 members, 147 `_internal` files, both images, linux-x64 converter 9d151b7f, ffmpeg 9eac5b2b, srtstripper 7cf020eb. Linux arm64 tar: 188 members, 145 `_internal` files, converter d0f2a279, ffmpeg 6e7b1d7d, srtstripper 8320b0f4. Linux musl tar: 12 members, only bin/srtstripper (8e7010cb) in bin/, no bin/yt-dlp, no bin/ffmpeg, no GPL texts, static converter 9d151b7f. Linux arm64 musl tar: 12 members, only bin/srtstripper (ccca994e), static arm64 converter d0f2a279. The linux payloads were listed and hashed here, not executed; the bundle job proofs stand.
- macOS pkg and windows setup.exe: file hashes and sizes match their release rows (table above). Neither was extracted or run here; the bundles job install/run/uninstall proofs stand.
- The release document gate answers VERDICT PASS on the repository root and on the extracted published windows tree.
- Links and served files: the Pages root and flow.html answer 200; the served install.sh at raw.githubusercontent.com/chezhenkie/ytsumrizer/main is byte-equal to the repository file (0272a51d...).

## Document checks

| file | claim | check |
|---|---|---|
| README.md:29 | --check prints the resolved paths and the yt-dlp check result | matches the published exe --check output above; no version is printed |
| README.md:58 | removal through Settings > Apps or the install folder's uninstaller | matches windows-installer.iss (registered uninstaller, no uninstaller shortcut) and installer-after.txt:9-11, which also carries the P72 settings warning |
| README.md:74 | --version pins a release from v2.15.0 on | matches install.sh:117-124, which dies on any other shape before the fetch |
| README.md:107, :145, :158 | glibc and macOS bundles carry yt-dlp, ffmpeg, srtstripper and converter; musl bundles carry cli, srtstripper and static converter, no GPL texts | matches the tar and zip listings above |
| requirements.md:30 | github.com, api.github.com and the redirect asset host | matches update.rs and install.sh |
| requirements.md:49-51 | toolchain 1.98.0 from rust-toolchain.toml; rust workflow Python 3.14 and 3.14.4, bundle jobs Python 3.13 | matches rust-toolchain.toml (channel 1.98.0) and the python-version lines in rust.yml and bundles.yml |
| THIRD-PARTY-NOTICES.md | five yt-dlp zips, four ffmpeg builds, seven srtstripper v1.6.6 assets, five converter v1.9.0 builds with sha256 | equal to the bundles.yml pins (the release document gate compares them) and to the payload hashes above |
| install.sh:84-93 | flavour order: an ldd answer naming musl selects musl, one naming glibc selects glibc, else the loader file decides | matches the code; the live shim check below runs the musl branch |
| install.sh:132-202 | reinstall stages beside the target under a trap, restores the aside tree on failure, keeps config/ | matches the code; the live reinstall below keeps the settings sentinel and leaves no stage folder |
| install.sh:179 | the payload binary must be executable, not merely present | matches the -x test |
| agent-skill/SKILL.md:15 | prerequisite v2.16.1 or newer off Windows; converter file names per platform | the names match resolve.rs converter names (resolve.rs:942-950) and the resources/ listings above; the published exe --help lists --copy-to |
| specsheet/01 FR-8 | -P temp always, -P home only for a non-absolute template | matches args.rs output_args:255-261 |
| specsheet/01 FR-13 | a saved yt_dlp_path resolving to the bundled payload takes the tree update | matches update.rs same_file and update_yt_dlp |
| specsheet/01 FR-18 | PATH entry carried exactly once, expand-var spelling counts as the same entry; removal through Settings > Apps or unins000.exe | matches windows-installer.iss:97-103 (the default-localappdata spelling handled explicitly, other spellings derived) and installer-after.txt |
| specsheet/01 FR-19 | musl bundle carries cli, srtstripper and static converter, no yt-dlp or ffmpeg | matches the musl tar listings above |
| specsheet/01 FR-16 | PE fields FileDescription, ProductName and OriginalFilename read ytsumrizer / ytsumrizer.exe | matches the extracted exe version fields above |
| specsheet/02 (capability table, crate list) | zip/tar.xz/tar.gz formats; ureq 3.4.2, flate2 1.1.10, zip 9.1.0, tar 0.4.46, lzma-rust2 0.15.8, windows-sys 0.61 | matches Cargo.toml and the Cargo.lock versions |
| specsheet/02:24 | guarded unwrap/expect sites are the only bare ones in production paths | corrected in this step (9791b50): config.rs cites now read 144-145,304, the help.rs:359 site is named as the unwrap it is, and the archive fixture builders (shipped for the packaged selftest; gz builder cfg(test) only) and the selftest harness lock reads (selftest/plumbing.rs) join the named exceptions - a scan of the shipped sources before the first cfg(test) module in each file returns exactly these sites plus the cfg(test)-gated testfake module |
| specsheet/04 IF-7 | rust gate job before the bundle jobs; musl jobs prove cli, srtstripper and converter static; every bundle job run-proves its converter | matches bundles.yml (the gate job, the file-static proofs, the per-job mdconvert fixture) |
| specsheet/05 | settings schema has 18 keys and no media type; FR-26 adds none | matches config.rs defaults() (18 entries, settings_version through playlist_max_items); the fresh extract carried no settings file |
| CHANGELOG.md | top chapter 2.16.1 | equals Cargo.toml 2.16.1; the audit fixes carry no chapter because no release carries them yet |
| docs/index.html | ytsumrizer brand and repository link | matches; the page carries no version claim |

## Live checks

Scratch installs in WSL (scratch homes under /home/user1linux/step5-homes, removed with the workspace scratch):

- A foreign regular file at ~/.local/bin/ytsumrizer: one refusal line, rc 1, ~/.local/share/ytsumrizer absent, the foreign file byte-identical after.
- A foreign symlink at the link path: refusal rc 1, the pointed-to file untouched, no tree installed.
- sh install.sh --version bogus: dies "--version must be latest or vX.Y.Z" rc 1 before any install tree exists.
- sh install.sh --lean --help: one ignored-flag line and the usage, rc 0.
- Real glibc install into a scratch HOME: rc 0, asset ytsumrizer-v2.16.1-linux.tar.gz, executable payload, own link in place. A sentinel config/settings.json written into the installed tree survives a reinstall byte-identical, with no .ytsumrizer-stage folder left in ~/.local/share. --uninstall then removes the tree and the link, rc 0.
- Musl flavour through an ldd shim naming musl: rc 0, asset ytsumrizer-v2.16.1-linux-musl.tar.gz, bin/ holds srtstripper only (no yt-dlp), and the installed musl cli answers --selftest 186/0 on the glibc host.

## Corrections

- specsheet/02:24 (9791b50): the config.rs guarded-site cites had drifted to 145-146,302 after the Step 4 code edits (now 144-145,304; cli_args/help.rs:359 is an unwrap, not an expect), and the exception list omitted the selftest harness lock reads in selftest/plumbing.rs while calling the archive fixture builders test-module-only (zip_with and tar_xz_with ship for the packaged selftest; only the gz builder is cfg(test)). No other tracked document needed an edit in this step; product code was not changed.
- Carried published-versus-HEAD divergences, recorded and left as they stand: the bundle README (4321d34f) predates the step 0 bundle-contents corrections now at HEAD (ef7ee13d) and ships corrected with the next bundle; the bundle flow image (08871478) predates the HEAD rebuild (a37c50ca, excluded scope above); the screenshot still reads its capture version in its header (deferred F12, the file unchanged at 30b77113). HEAD carries the P01-P85 fixes with no release yet; the next bundle dispatch is their first bundle proof.

## Workspace and git

- Scratch used by this step (step5-scratch-v2161 in the workspace root with the extracted windows zip, the published-exe fixture and the check logs, and step5-homes in the WSL home) was removed after the checks.
- No stray work folders (.ytsumrizer-tmp, ytsumrizer-downloads, target/, zip-test, inst-test) in the workspace root. Untracked before and after: PLAN-ytsumrizer-agent-skill.md only, the owner plan file; it stays. Ignored content: releases/ only, holding v2.16.1-published as the local backup of the published payload.
- No ytsumrizer, rustc, yt-dlp, ffmpeg or srtstripper process was running after the checks. An unrelated cargo test for another project was running in the same WSL distribution at that point; it was left alone.
- origin is the only remote; 49 tags; no stash; one worktree; git fsck reports no dangling objects.

## Step 5 verdict

Closed. The documents match the code at HEAD and the published v2.16.1 artifact (with the recorded carried divergences), the record stands fully ticked and closes with this check, and the workspace is clean apart from the owner plan file and the kept releases/ backup. The audit is complete; the next release (on the user's word) carries the P01-P85 fixes, the corrected documents and the first bundle proof of HEAD.
