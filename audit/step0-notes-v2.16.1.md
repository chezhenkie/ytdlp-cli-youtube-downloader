# Step 0 - ytsumrizer v2.16.1 document and workspace check

Scope: the shipped product at v2.16.1 - rust-src/, install.sh, .github/workflows, README.md, requirements.md, THIRD-PARTY-NOTICES.md, CHANGELOG.md, RELEASE-NOTES.md, specsheet/00-06, agent-skill/SKILL.md, docs/index.html, and the nine published v2.16.1 assets. Product code was not changed. Line numbers below name the files at fe28d21, before this step's corrections.

Excluded, carried from the previous audit scope: the screenshots and the process-flow diagram (resources/screenshot ytsumrizer.png, resources/archify flow ytsumrizer.png, docs/flow.html, docs/flow.workflow.json) are not audited here. Their staged hashes were recorded only to pin the published bytes.

## State verified

- HEAD fe28d2190024c648c017fc93a4742e408357830a on main, equal to origin/main, working tree clean before this step except the untracked owner plan file.
- Latest release: v2.16.1, name "ytsumrizer v2.16.1", not draft, not prerelease, target main. The release body equals the notes asset plus GitHub's trailing newline.
- Tag v2.16.1 is lightweight on 477b954, the notes commit. The tag tree's RELEASE-NOTES.md starts with the v2.16.1 heading, like HEAD. HEAD is 3 commits ahead (b45e6bb gate evidence, 0e4e30d live skill proof, fe28d21 flow re-pin); the diff from the build commit d517d0c to HEAD touches only RELEASE-NOTES.md, docs/flow files, the flow image and specsheet/06 gate rows, so no code changed after the build.
- Nine assets, names and sizes equal RELEASE-NOTES.md and the GitHub asset digests:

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

Every row above matches the local published copy in releases/v2.16.1-published, the release API digest and the Checksums block in RELEASE-NOTES.md. Cargo.toml and both Cargo.lock entries read 2.16.1, and CHANGELOG.md's top chapter is 2.16.1.

## Artifact checks

- Windows zip: 139 `_internal` files, both images and the x64 converter; README.md 4321d34f and the screenshot 30b77113 equal the repository files at the build commit (the README also equals HEAD before this step), and the flow image is 08871478, the build-commit file. `ytsumrizer --selftest` reports 186 checks, 0 failed; `--check` prints the seven resolved fields with settings exists=False on the fresh extract and yt-dlp check ok; FileVersion 2.16.1.0, ProductName and FileDescription ytsumrizer. PE gate PASS on the cli (13 imports) and on bin/srtstripper.exe (3 imports), no vcruntime or msvcp entry. Payload hashes equal the pins: ffmpeg 4044b392, srtstripper 721929f7, converter 5e1d3418. The published exe converted a fixture markdown through --mdconvert (html landed beside it, rc 0).
- Windows arm64 zip: 135 `_internal` files, both images and the arm64 converter (508c6069, no x64 converter), srtstripper 71ef1151, the x64 ffmpeg 4044b392. PE gate PASS on the cli (12 imports) and the srtstripper (3). The arm64 binaries were not executed on this x86_64 host; the arm runner proof in bundles run 48544250415 stands.
- Linux tar (listed and hashed, not executed here): 160 files, 147 `_internal` files, both images and the linux-x64 converter; payloads hash to the pins (ffmpeg 9eac5b2b, srtstripper 7cf020eb, converter 9d151b7f). The musl tar carries 9 files with only bin/srtstripper (8e7010cb) in bin/ and the static converter staged at 9d151b7f; the arm64 musl tar carries only bin/srtstripper (ccca994e) and the static arm64 converter at d0f2a279. Neither carries bin/yt-dlp or bin/ffmpeg.
- macOS pkg: the file hash and size match its release row. The payload was not extracted here; the bundles job proof (installed, ran, uninstalled, converter deployment target 11.0 under the 15.0 floor) is recorded in RELEASE-NOTES.md and specsheet/06.
- The release document gate answers VERDICT PASS on the repository root and on both extracted windows trees.
- CI: rust.yml run 48552954577 on HEAD fe28d21 is success; rust.yml run 48544245896 and bundles.yml run 48544250415 on the build commit d517d0c are success. The suite at the build commit is 266 lib tests (264 passing, 2 ignored) plus three integration suites, per RELEASE-NOTES.md and specsheet/06; the code is unchanged since that commit. The source suite was not re-run here: no cargo sits on this Windows host and the WSL shell was refused this session, so the CI runs carry the suite evidence.
- Links: the Pages root, flow.html and the raw install.sh all answer 200. The served install.sh was byte-equal to the repository file (e102bb6e) before this step's edit; it diverges until this commit is pushed.

## Claims checked and fixed

All fixes are documentation or installer text. No product code changed.

| file:line | claim | correction and evidence |
|---|---|---|
| README.md:9, README.md:107, requirements.md:18 | the Windows, glibc and macOS bundles carry the cli, yt-dlp, ffmpeg and the srt stripper | every bundle also carries its platform converter in resources/ (extracted windows and arm64 zips, linux and musl tar listings, bundles.yml pins). |
| README.md:107, requirements.md:19 | the musl bundles carry the cli and the srt stripper only | the musl bundles also carry the static converter; no yt-dlp or ffmpeg is bundled (tar listings above). |
| README.md:180 | the Windows bundles also carry the converter exe in resources/ | every bundle carries its platform converter there since v2.16.1. |
| specsheet/01 FR-8 (:25) | -P home and -P temp both skipped unless the template is absolute | -P temp always, -P home only when the template is not absolute (args.rs output_args:247-253). |
| specsheet/01 FR-13 (:38) | a truthy yt_dlp_path keeps the -U branch | a resolved path that canonicalizes to the bundled payload takes the tree update even when saved (update.rs same_file and update_yt_dlp:422-473, test a_saved_bundled_path_still_updates_the_tree). |
| specsheet/01 FR-19 (:62), FR-25 (:74), NFR-1 (:80); specsheet/02 (:36, :38) | the musl bundles carry the cli and the srtstripper only, no third-party payloads; the arm64 musl bundle carries the cli and srtstripper only | both musl bundles also stage the static converter in resources/ run-proved in their bundle jobs (tar listings and bundles.yml); the converter is a bundled MIT binary, so the no-third-party wording is gone. |
| specsheet/01 FR-21 (:66) | the run renames every *.description in the output folder; report_saved skips only .description and .txt | only fresh descriptions (new or mtime-moved against a pre-pass snapshot) are renamed (exec.rs rename_fresh_descriptions:249-265), and report_saved also skips .srt/.vtt/.ass/.ssa (exec.rs:939). |
| specsheet/01 NFR-5 (:90) | the repo carries no binaries | the tracked converter exe in resources/ is the one exception (NFR-8, git ls-files). |
| specsheet/05 FR-26 row (:57) | bundles.yml carries the converter in the three windows proofs and asserts its absence in every non-windows stage | since v2.16.1 every bundle stages its platform build and run-proves it on a fixture (bundles.yml converter pins and stage steps; RELEASE-NOTES.md Verified). |
| install.sh:10-12, :34-35 | the musl bundle is cli only | the musl bundle is the cli, the srtstripper and the static converter; the glibc bundle also carries the converter. |
| install.sh:45 | --lean/--portable is ignored because the bundle always includes ffmpeg | one ignored-flag line with no ffmpeg claim (the musl bundle carries none); live check `sh install.sh --lean --help` prints the line and the usage, rc 0. |
| agent-skill/SKILL.md:15 | the product prerequisite is v2.16.0 or newer | the full flow needs v2.16.1 on Linux and macOS, where v2.16.0 carried no converter; v2.16.0 remains the first release with the modes. |
| .github/workflows/bundles.yml:16, :657, :711, :737 | cli-only shape / cli-only payload step names | step and comment names say no yt-dlp payload and name the static converter beside the srtstripper; text only. |

Records left as history, not rewritten: CHANGELOG.md chapters before 2.16.1 (the 2.16.0 chapter's Windows-only converter sentences were true at that release), RELEASE-NOTES.md (a published asset), specsheet/03 decision records and the older specsheet/06 gate rows.

## Claims checked and matching

- README.md:29 `--check` prints the resolved paths and the yt-dlp check result (artifact --check output; resolve.rs show_check); no version is printed.
- README.md:58 removal through Settings > Apps or the install folder's uninstaller (windows-installer.iss registers the uninstaller and creates no uninstaller shortcut; installer-after.txt:9-10 agrees).
- README.md:74-75 and install.sh: `--version` pins a release from v2.15.0 on; install.sh reads exactly one digest row per flavour from the notes asset and refuses a foreign file or link at the link path before the tree is touched (install.sh:99-106, :127-145); musl detection is the ldd check plus the /lib/ld-musl-*.so.1 existence check (:80-84).
- The settings schema has 18 keys and no media type (config.rs defaults():55-79); the README menu table's defaults match it; config/settings.json is created on the first run (exists=False on the fresh extract).
- No release since v2.1.1 publishes a bare cli image (README.md:169, RELEASE-NOTES.md:37); the updater lifts the cli out of the platform bundle; payload digests in THIRD-PARTY-NOTICES.md (five yt-dlp zips :28-38, srtstripper v1.6.6 seven assets :80-94, converter five builds :102-115) equal the bundles.yml pins, and the artifact payloads hashed above match them.
- THIRD-PARTY-NOTICES.md:24 menu item 12 replaces the yt-dlp pair as a tree; item 13 is the auto-update toggle.
- The CLI help text matches IF-1 and FR-26: the staged exe's --help lists -s/--summary requiring --copy-to, -md/--mdconvert, --convertok and [url ...], and the --check/--update lines say what the modes do.
- find_converter prefers the platform converter name with the x64 name as fallback, under root resources/ then each ancestor (resolve.rs:917-944); the published windows exe converted a fixture through it.
- specsheet/04 IF-7 and the FR-26 text in specsheet/01 match bundles.yml: pinned converter digest asserted in every stage, per-platform staging, fixture run proof in every bundle job, srtstripper smoke in every job.
- specsheet/04 IF-3's parse-miss note still exists for a zero-exit pass with no codes read (exec.rs sub_success_lines:62-74); the one-line failure verdict is reserved for a pass that wrote nothing.
- requirements.md:30 names github.com, api.github.com and the redirect asset host; requirements.md:51 Python 3.14 in CI (rust.yml runs the width/printable pins on the ubuntu leg at Python 3.14 and the crate digest pins on every test leg, macos-15 included).

## Open claims

| sev | file | claim and evidence | recommendation |
|---|---|---|---|
| Medium | README.md in the published v2.16.1 bundles (staged hash 4321d34f) | the shipped README still says the musl bundles carry the cli and the srt stripper only (:107) and that the Windows bundles also carry the converter (:180). The artifacts themselves carry the converter everywhere, as the hashes above show. | Fixed at HEAD in this step; the next bundle ships the corrected README. The published assets stay as they are. |
| Low | installed skill copy (outside this repo) | the installed agent-skill copy on this machine still carries the v2.16.0 prerequisite floor. This step edited only the repository source. | Refresh the installed copy from the repository when convenient. |
| Low | CHANGELOG.md 2.16.0 chapter, specsheet/03 phase records | the Windows-only converter and cli-only musl wording of their time. | Left as history; the current-status documents are corrected above. |

Carried notes, not findings: the flow image at HEAD (fe28d21 rebuild, a37c50ca) is not the one inside the published bundle (08871478); the screenshot header still reads its capture version (deferred F12 from the previous audit, file unchanged at 30b77113). Both belong to the next bundle and the deferred screenshot retake, not to this pass.

## Workspace and git

- Untracked before this step: PLAN-ytsumrizer-agent-skill.md only, the owner plan file; it stays.
- Ignored content: releases/ only, holding v2.16.1-published (nine files, 328215510 bytes) as the local backup of the published payload.
- No stray work folders (`.ytsumrizer-tmp`, `ytsumrizer-downloads`, `target/`, zip-test, inst-test) and no ytsumrizer, cargo, yt-dlp, ffmpeg or srtstripper process was running before or after the artifact checks.
- Scratch used by this step (step0-scratch-v2161 with the extracted windows zips and the converter fixture) was removed.
- Remote origin is https://github.com/chezhenkie/ytsumrizer.git and is the only remote. 49 tags; no stash; one worktree. `git fsck --dangling` reports nothing.

## Step 1 verdict

Ready for step 1, the zero-knowledge code-only audit. The tree is clean after this commit and the scope is frozen from the start of step 1 until the plan is accepted. Carried into step 1 as an artifact note only: the published v2.16.1 README lines above, which are fixed at HEAD and ship with the next bundle.
