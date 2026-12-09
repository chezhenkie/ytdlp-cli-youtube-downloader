# Step 5 - ytsumrizer post-audit document and workspace check

Scope: the shipped product at HEAD (0130ee9) after the P01 through P21 work - rust-src/, install.sh, .github/workflows, README.md, requirements.md, THIRD-PARTY-NOTICES.md, CHANGELOG.md, RELEASE-NOTES.md, specsheet/00-06, docs/, and the nine published v2.15.0 assets. Product code was not changed in this step.

Excluded by the owner: the screenshots and the process-flow diagram (resources/screenshot ytsumrizer.png, resources/archify flow ytsumrizer.png, docs/flow.html, docs/flow.workflow.json) stay deferred and are not audited here.

## State verified

- HEAD 0130ee9 on main equals origin/main after the push; working tree clean; the ignored content is releases/ only.
- rust.yml run 48242245955 on 0130ee9 is green (six jobs: test windows, test ubuntu, test macos, windows release and PE import assertions, linux release builds, dependency audit). Suite: 241 lib tests, 239 passed and 2 ignored; the three integration suites passed 1 test each; doc-tests 0. fmt and clippy with warnings denied are clean on all three test legs.
- Latest release: v2.15.0, name "ytsumrizer v2.15.0", not draft, not prerelease, target main; nine assets.
- The eight products in releases/v2.15.0-published hash-match their RELEASE-NOTES.md rows and their GitHub api digests and sizes: linux 62227073 bc60c7ec..., linux arm64 60566118 e8061170..., linux musl 2243939 d4c41fdf..., linux arm64 musl 2090031 2ec7cb49..., macos arm64 pkg 70424241 a7fd057b..., windows zip 42251369 771ed256..., windows setup 34465261 bd286504..., windows arm64 45510135 986d33f7....
- Tag v2.15.0 is lightweight on 6c2a9c4 and its tree still carries the v2.14.1 RELEASE-NOTES.md; recorded history under P21, not moved.
- Published notes asset: 6185 bytes, digest 4c4cb20b..., equal to the release body. HEAD RELEASE-NOTES.md: 6198 bytes, digest a738935c..., differing in one v2.15.0 sentence that P11 corrected ("No release since v2.1.1 publishes a bare cli image"). The checksums block and all eight rows are unchanged; the published asset keeps the old sentence by design.

## Document checks

| file | claim | check |
|---|---|---|
| README.md:29 | --check prints the resolved paths and the yt-dlp check result | matches resolve.rs show_check; no version is printed |
| README.md:56 | removal through Settings > Apps or the install folder | matches the .iss and installer-after.txt; no Start Menu uninstaller sentence remains |
| README.md:72 | --version pins a release from v2.15.0 on | matches install.sh, which refuses older tags |
| README.md:123 | no release since v2.1.1 publishes a bare cli image | matches the release history; the P11 grep is empty |
| requirements.md:30 | github.com, api.github.com and objects.githubusercontent.com | matches update.rs; the redirect behavior is described |
| THIRD-PARTY-NOTICES.md:26-36 | five yt-dlp zips with sha256, release 2026.08.19 | equal to the bundles.yml pins |
| THIRD-PARTY-NOTICES.md:78-92 | srtstripper v1.6.6, seven assets with sha256 | equal to the seven bundles.yml pins |
| install.sh:1-30 | refusal of a foreign link; --version v2.15.0 example; musl note | matches the guard and the usage text; the step 0 stale lines stay fixed |
| specsheet/01 FR-18, FR-20 | one bundle per platform; static CRT; PE gates on both Windows binaries at release | matches bundles.yml |
| specsheet/01 FR-22 | Ctrl+C on the summary prompt ends rc -1; fresh description only | matches exec.rs StopKind and descriptions_snapshot |
| specsheet/03 | no "07 register note" citation | the P11 grep is empty |
| specsheet/04 IF-7 | crate digest pins on every test leg; v1.6.6 payloads | matches rust.yml and bundles.yml |
| specsheet/05 NFR-1 | cli asserted at build, both Windows binaries at release | matches rust.yml and bundles.yml |
| CHANGELOG.md:3 | top chapter 2.15.0 | equals rust-src/Cargo.toml version 2.15.0; the next chapter lands with the next release |
| exec.rs, update.rs, args.rs, exec/srtstripper.rs, tty.rs, net.rs, plumbing.rs, config.rs | P02 through P20 behavior | re-read at HEAD: temp path always and home only for a relative template (args.rs:249-255), control cut in clean_url (args.rs:52), PASS required (exec/srtstripper.rs:160), daily stamp before the fetch (update.rs:707-711), KeyWatch from stdin_is_tty (tty.rs:1116), USER_AGENT ytsumrizer, py_opt_str quotes once, defaults carry 18 keys and no type |

## Artifact checks

- The release document gate against the current tree answers VERDICT PASS (rust-src/tools/check_release_docs.py .).
- The gate against the extracted published windows zip answers VERDICT FAIL with 7 failures: the five yt-dlp asset rows are absent, the README lacks the install-folder line, and it still names the Start Menu uninstaller. The published THIRD-PARTY-NOTICES.md hashes to 707da621..., equal to the step 0 record.
- PE imports of the published windows zip: the cli answers VERDICT PASS (13 system DLLs); the published srtstripper answers VERDICT FAIL because it imports VCRUNTIME140.dll. That is the v2.15.0 artifact state; the next bundle carries the v1.6.6 static build and both gates.

## Live checks

- install.sh in a scratch WSL HOME with a foreign regular file at ~/.local/bin/ytsumrizer: one refusal line, rc 1, ~/.local/share/ytsumrizer absent, the foreign file untouched.
- The served install.sh at raw.githubusercontent.com/chezhenkie/ytsumrizer/main is byte-equal to the repository file (e102bb6e...).

## Corrections

- The handoff carried two stale numbers: the suite is 241 lib tests (239 passed, 2 ignored), not 242, and the published notes asset no longer equals HEAD. Both are corrected in the handoff.
- No tracked document needed an edit in this step.

## Workspace and git

- No stray work folders (`.ytsumrizer-tmp`, `ytsumrizer-downloads`, `target/`, zip-test, inst-test); the step 5 scratch folder and the WSL scratch HOME were removed.
- No ytsumrizer, cargo, yt-dlp, ffmpeg or srtstripper process was running.
- origin is the only remote; 44 tags; no stash; one worktree; git fsck reports no dangling objects.
- The tree is clean and equal to origin/main at 0130ee9.

## Step 5 verdict

Closed. The documents match the code and the published artifact, and the workspace is clean and pushed. The audit is complete; P21 applies at the next tag. The next release carries the fixed documents, the v1.6.6 stripper and the release document gate.

## Follow-up (v2.15.1 release)

The first bundles dispatch after this check (run 48306686992 on 2277f2b) failed all seven jobs at the packaged selftest: its two absolute-template checks still asserted the pre-P06 argv (no -P, no temp work folder). a5f6038 syncs the checks to the shipped behavior (temp present, no home) and the rerun (run 48307321156) is green with selftest 186/0. Step 5 ran no new bundle, so the gap sat in the tree's selftest code, not in the published v2.15.0 artifact.
