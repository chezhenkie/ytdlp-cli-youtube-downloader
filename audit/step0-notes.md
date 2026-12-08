# Step 0 - ytsumrizer v2.15.0 document and workspace check

Scope: the shipped product at v2.15.0 - rust-src/, install.sh, .github/workflows, README.md, requirements.md, THIRD-PARTY-NOTICES.md, CHANGELOG.md, RELEASE-NOTES.md, specsheet/00-06, docs/, and the nine published v2.15.0 assets. Product code was not changed.

Excluded by the owner: the screenshots and the process-flow diagram (resources/screenshot ytsumrizer.png, resources/archify flow ytsumrizer.png, docs/flow.html, docs/flow.workflow.json) are not audited here and were not changed.

## State verified

- HEAD d8d5779c2a4495ff524aba26f8383a5b9c7d508f on main, equal to origin/main, working tree clean before this step.
- Latest release: v2.15.0, name "ytsumrizer v2.15.0", not draft, not prerelease, published 2026-12-08T22:11:14Z, target main.
- Tag v2.15.0 is lightweight on 6c2a9c4, the build commit. The tag is 3 commits behind HEAD (89abc75 release notes, 320620f gate evidence, d8d5779 audit folder).
- Nine assets, names and sizes equal RELEASE-NOTES.md and the GitHub asset digests:

| asset | bytes | sha256 prefix |
|---|---|---|
| ytsumrizer-v2.15.0-windows.zip | 42251369 | 771ed256 |
| ytsumrizer-v2.15.0-windows-setup.exe | 34465261 | bd286504 |
| ytsumrizer-v2.15.0-windows-arm64.zip | 45510135 | 986d33f7 |
| ytsumrizer-v2.15.0-linux.tar.gz | 62227073 | bc60c7ec |
| ytsumrizer-v2.15.0-linux-arm64.tar.gz | 60566118 | e8061170 |
| ytsumrizer-v2.15.0-linux-musl.tar.gz | 2243939 | d4c41fdf |
| ytsumrizer-v2.15.0-linux-arm64-musl.tar.gz | 2090031 | 2ec7cb49 |
| ytsumrizer-v2.15.0-macos-arm64.pkg | 70424241 | a7fd057b |
| RELEASE-NOTES.md | 6185 | 4c4cb20b |

Every row above matches the local published copy, the release API digest and the Checksums block in RELEASE-NOTES.md. The release body is byte-equal to RELEASE-NOTES.md.

## Artifact checks

- Windows zip: 139 `_internal` files and both resources images; README.md fbd82181, screenshot 90a65d9f and flow image b91bd710 equal the repository files; `ytsumrizer --selftest` reports 186 checks, 0 failed; FileVersion 2.15.0.0, ProductName and FileDescription ytsumrizer; PE import table has 13 system DLLs and no vcruntime or msvcp entry.
- Linux tar: 147 `_internal` files and both images; README and images hash-equal to the repository; selftest 186/0; `--check` lists platform, root, yt-dlp binary, check result, ffmpeg dir, output folder, settings file and resolves `ytsumrizer-downloads`.
- Musl tar: static-pie x86_64 ELF, only `bin/srtstripper` in `bin/`, selftest 186/0.
- macOS pkg: identifier com.github.chezhenkie.ytsumrizer, version 2.15.0, install-location /; payload 182 entries with 160 `_internal` files and the shipped uninstall-macos.sh; ffmpeg e7b9fcd9 and srtstripper 4d70f004 match the pins.
- Payload digests equal bundles.yml and THIRD-PARTY-NOTICES.md: windows ffmpeg 4044b392, windows srtstripper 8cd030d4, linux ffmpeg 9eac5b2b, linux srtstripper 85196f96, linux arm64 ffmpeg 6e7b1d7d, linux arm64 srtstripper 25b2ca6e, musl srtstripper 0a1a7ae0, arm64 musl srtstripper 9218bb78.
- Bundled payloads run: ffmpeg n8.1.2, yt-dlp 2026.08.19, srtstripper 1.6.4 usage line.
- Test suite at HEAD: 233 lib tests (231 passed, 2 ignored) plus exec_100_runs, release_digests and settings_roundtrip, all green. fmt and clippy evidence: rust.yml run 48171677080 on 6c2a9c4 is green (6 jobs); bundles.yml run 48171684418 on 6c2a9c4 is green (7 jobs).
- Links: repository, Pages root, flow.html and the raw install.sh all answer 200. The served install.sh and flow.html were byte-equal to the repository files before this step.

## Claims checked and fixed

All fixes are documentation or installer text. No product code changed.

| file:line | claim | correction and evidence |
|---|---|---|
| README.md:29 | `--check` prints paths and versions | prints resolved paths and the yt-dlp check result; no version is printed (actual output, resolve.rs `show_check`). |
| README.md:56 | remove with the Start Menu uninstaller | the .iss creates only an app shortcut (windows-installer.iss:57-59); the uninstaller is registered in Settings > Apps and sits at unins000.exe. |
| README.md:72 | `--version <tag>` pins a release | only tags with ytsumrizer asset names work; older tags carry ytdlp-cli names and the script refuses them. |
| README.md:101 | config/settings.json is in the installed tree | the file is created on the first run; `--check` reports exists=False on a fresh extract. |
| README.md:123 | no release publishes a bare cli image | false for v2.0.0 and v2.1.0 (release pages); corrected to "since v2.1.1". |
| README.md:171 | musl bundles carry no third-party binaries | the bundle carries the srtstripper; the text now says no ffmpeg and no yt-dlp. |
| THIRD-PARTY-NOTICES.md:22 | menu item 13 replaces the yt-dlp pair | item 12 runs the updaters; item 13 is the auto-update toggle (menu.rs, ui.rs). |
| THIRD-PARTY-NOTICES.md:26-36 | yt-dlp named without asset or digest | added the 2026.08.19 asset and sha256 for all five platform zips from bundles.yml. |
| rust-src/packaging/installer-after.txt:9 | uninstaller in the Start Menu | replaced with Settings > Apps or unins000.exe in the install folder. |
| install.sh:7,47 | --version example v2.3.0 | v2.3.0 has no ytsumrizer asset; example changed to v2.15.0. |
| specsheet/00-overview.md:9 | shipped through v2.14.1 | through v2.15.0. |
| specsheet/01-problem-goals.md:5,7 | non-affiliation in README.md line 1 | it is README.md line 7; line 1 is the title. |
| specsheet/01-problem-goals.md:25 | pinned source resources/ytdlp-master.zip | the file does not exist; the source is yt-dlp 2026.08.19. |
| specsheet/01-problem-goals.md:53 | `--check` prints the yt-dlp version | it prints the check result. |
| specsheet/01-problem-goals.md:60 | release page carries six files; lean bundle | nine assets (eight products and the notes); the platform bundle. |
| specsheet/01-problem-goals.md:64 | four srtstripper builds; lean/portable bundles | seven srtstripper builds per TPN; one bundle per platform and architecture. |
| specsheet/02-architecture.md:34 | all 16 schema fields | 18 keys in config.rs defaults() and specsheet 05. |
| specsheet/04-interfaces.md:7 | reference resources/ytdlp-master.zip | the file does not exist; the reference is yt-dlp 2026.08.19. |
| specsheet/05-data.md:46 | release_asset names three bundles | names the six cli-bearing bundles; macOS answers None (update.rs tests). |

Records left as history, not rewritten: CHANGELOG entries before 2.15.0, RELEASE-NOTES.md (a published asset, byte-equal to the release body), and specsheet/03 and the older specsheet/06 gate rows. specsheet/03:3 already says records written before the rename keep the earlier ytdlp names.

## Open claims

| sev | file:line | claim and evidence | recommendation |
|---|---|---|---|
| High | requirements.md:18, RELEASE-NOTES.md:21, RELEASE-NOTES.md:55 | "no Visual C++ redistributable" and "both exe files are statically linked"; both Windows srtstripper.exe builds import VCRUNTIME140.dll (pe_imports.py). | Fix the artifact, not the promise. See the note below. |
| Medium | RELEASE-NOTES.md:28 | THIRD-PARTY-NOTICES.md in every artifact "names the exact asset and digest of every bundled binary". The v2.15.0 artifact TPN (707da621) names ffmpeg and srtstripper but not the yt-dlp zips. | HEAD's TPN now carries the five yt-dlp asset digests; the next bundle will satisfy the claim. The published v2.15.0 asset still does not. |
| Medium | README.md:56 and installer-after.txt:9 in the v2.15.0 artifacts | both pointed at a Start Menu uninstaller. The .iss has no such shortcut (windows-installer.iss:57-59). | Fixed at HEAD; the published v2.15.0 zip, setup and bundles still carry the old text. Rebuild or accept for v2.15.0. |
| Medium | git tag v2.15.0 | bundles.yml:3-6 says the release commit carries the digests and the tag follows. 6c2a9c4 still has the v2.14.1 RELEASE-NOTES.md; the v2.15.0 notes landed in 89abc75 after the tag. The published notes asset equals HEAD (4c4cb20b), not the tag. | Note for the release process; no user-facing claim is broken. Consider tagging the notes commit next time. |
| Low | RELEASE-NOTES.md:43 | "No release publishes a bare cli image" is false for v2.0.0 and v2.1.0. | Published asset, left unchanged; README corrected at HEAD. |
| Low | specsheet/03-native-decisions.md:29 | cites a "07 register note" but specsheet/ has only 00-06. | Name the external register or remove the parenthetical. |

The VCRUNTIME140 item: both `bin/srtstripper.exe` builds (x64 and arm64) import VCRUNTIME140.dll and the api-ms-win-crt set. The bundle's copy is `bin/_internal/VCRUNTIME140.dll`, which is not on the stripper's DLL search path.
On a host without the Visual C++ runtime the stripper cannot start, so the summary strip fails and the summary falls back to the audio question.
The text was left unchanged because the product promise is the thing to repair: copy VCRUNTIME140.dll beside `bin/srtstripper.exe` in the Windows bundles, or build the stripper with the static CRT, and add a pe_imports assertion for the stripper.

## Workspace and git

- Untracked or ignored before this step: `releases/` only. It holds 113 files, 2.38 GB: v2.11.1-ci through v2.14.1-ci (six folders, 305 MB each), v2.15.0-ci and v2.15.0-published.
- Proposed destructive cleanup, awaiting the owner: delete the six pre-v2.15.0 CI folders (about 1.83 GB). Keep v2.15.0-ci and v2.15.0-published as the v2.15.0 evidence.
- No stray work folders (`.ytsumrizer-tmp`, `ytsumrizer-downloads`, `target/`, zip-test, inst-test) and no ytsumrizer, cargo, yt-dlp, ffmpeg, python or node process was running.
- Scratch used by this step (audit/_scratch and audit/_release.json) was removed. The temporary WSL copies under /tmp were removed.
- Remote origin is https://github.com/chezhenkie/ytsumrizer.git and is the only remote. 44 tags local and remote (8 annotated, 36 lightweight); no stash; one worktree.
- `git fsck --dangling` reports four dangling commits, no dangling blobs or trees: bda5d8d, ecc8843, 14ba696, 5cfdee0 (all 2026-12-08). Reported, not pruned.

## Step 1 verdict

Ready for step 1. The tree is clean after this commit and the scope is frozen. Carry the VCRUNTIME140 finding into step 1 as an artifact defect; it does not block the code-first pass.
