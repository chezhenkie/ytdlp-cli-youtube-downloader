# ytsumrizer v2.15.1

The audit-fix release. The features, menu, keys, settings schema (18 keys) and arguments are the same as v2.15.0; the fixes below change behavior only where v2.15.0 was wrong. The yt-dlp and ffmpeg payloads are unchanged; the srtstripper moves to 1.6.6.

## What changed vs v2.15.0

- **The Windows srtstripper is statically linked.** v2.15.0 shipped the 1.6.4 build, which imports VCRUNTIME140.dll; on a PC without the Visual C++ runtime the strip step could not start and the summary fell back to the audio question. The bundles now carry the 1.6.6 build, linked against the static CRT, and both Windows bundle jobs assert its import table.
- **The release documents are gated before the archive is built.** THIRD-PARTY-NOTICES.md names the five yt-dlp zips with their sha256, and the README and the setup's after-install text point at Settings > Apps or unins000.exe instead of a Start Menu uninstaller.
- **`install.sh` refuses a foreign link.** A file or link at `~/.local/bin/ytsumrizer` that is not this installation's own stops the install with one line and rc 1 before the install tree is touched; the uninstall path keeps the same test.
- **The updater treats a saved path to the bundled yt-dlp as the tree.** The onedir payload is updated as a tree even when `yt_dlp_path` names it, and a failed daily check records its stamp instead of retrying on every menu start.
- **The download and summary passes:** an absolute filename template sends its part files to the work folder, so an escape removes them; only descriptions written by the run are renamed, a stripper that exits 0 without its PASS line counts as a failure, Ctrl+C during the offered-track probe ends with rc -1, and a fresh subtitle is never reported as the saved file.
- **A pasted url is cut at the first control character** before it reaches a painted row or the yt-dlp arguments.
- **Smaller fixes:** a failed settings save leaves no settings.tmp, the Windows escape watcher is inert when stdin is not a terminal, the `--check` and `--update` help lines match what they do, the HTTP user agent is `ytsumrizer`, a selftest failure shows one pair of quotes, and the printable table is pinned by a digest test.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytsumrizer-v2.15.1-windows.zip` | 42.3 MB | Windows x86_64: ytsumrizer.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the statically linked srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.1-windows-setup.exe` | 34.5 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytsumrizer` on PATH, with an uninstaller. |
| `ytsumrizer-v2.15.1-windows-arm64.zip` | 45.6 MB | Windows on arm64: the arm64 ytsumrizer.exe, the arm64 yt-dlp onedir tree, the arm64 static srtstripper and the x64 ffmpeg under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytsumrizer-v2.15.1-linux.tar.gz` | 62.2 MB | Linux x86_64: ytsumrizer, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.1-linux-arm64.tar.gz` | 60.6 MB | Linux arm64: the arm64 ytsumrizer, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.1-linux-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytsumrizer-v2.15.1-linux-arm64-musl.tar.gz` | 2.1 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytsumrizer-v2.15.1-macos-arm64.pkg` | 70.4 MB | macOS installer for Apple silicon: ytsumrizer, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The two musl bundles ship no third-party binaries.

## Checksums

```
2a1bd331c0ca240306b64802c07888b0af92fd3a78a0892686075608977c6887  ytsumrizer-v2.15.1-linux-arm64.tar.gz
9598c17b986ddb6c4c61b5ca811d021e344aad2129e963fa2fcca0892e23fb0e  ytsumrizer-v2.15.1-linux-arm64-musl.tar.gz
02653e2290d854097f57d149a9bd7a703aec835f453e5f3c76959f1d7b2556ab  ytsumrizer-v2.15.1-linux.tar.gz
fd865ceb6a5d7d6e5a91e495f891b269e8800ec0a2636f88d230593692000217  ytsumrizer-v2.15.1-linux-musl.tar.gz
1fc499d9b15709719be2f8a84ce7db2c075f107fbf124f1d8a7f0d1c151f06cb  ytsumrizer-v2.15.1-macos-arm64.pkg
1bc70a6ee71c6e812deb98adff1c8b09ca330b7277ce651bf2fd42188aa277c5  ytsumrizer-v2.15.1-windows-arm64.zip
9fb0ff555d1d9815bdd0e0d81182adf7041ebe4559c3f70987deec5935d5675a  ytsumrizer-v2.15.1-windows-setup.exe
b44d964e1ba23875ed5645f5c758f5c5ba0f5b57321c6ed79cfcba5809932549  ytsumrizer-v2.15.1-windows.zip
```

No release since v2.1.1 publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48307321156 on a5f6038; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images; both windows jobs asserted the PE import tables of the cli and the srtstripper; the setup and pkg jobs installed, ran and uninstalled their products. rust.yml run 48307309621 on a5f6038 is green on windows, ubuntu and macos, including fmt, clippy with warnings denied, the unit tests, the PE import assertions and the dependency audit.

Local proof from the CI bytes: every product hash-matches its checksum row. The windows zip expands with 139 `_internal` files and both images, answers selftest 186/0, reads FileVersion 2.15.1.0, and both its exe files pass the PE gate (the cli with 13 imports, the srtstripper with 3). The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and `--check` resolves the bundled yt-dlp and the bin ffmpeg; its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 7cf020eb...). The musl tar is static-pie with only bin/srtstripper (8e7010cb...) and answers selftest 186/0. The bundles carry the README and both images of the build commit: README.md f32d1df1..., `resources/screenshot ytsumrizer.png` 90a65d9f... and `resources/archify flow ytsumrizer.png` b91bd710... equal the repository files.

The suite at this commit is 241 lib tests (239 passing, 2 ignored) and three integration suites, all green.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
