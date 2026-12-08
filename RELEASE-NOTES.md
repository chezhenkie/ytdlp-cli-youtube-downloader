# ytdlp cli v2.13.0

A fix and feature release. A long video title now stays on one line above the progress, and the `s` summary saves the video description with its links.

## What changed vs v2.12.0

- **A long title is cut to the window.** The title line above the progress wrapped at the console width, and the next stage frame then cleared only the last visual row, so the progress painted under a stray fragment. The name is now cut to the window width with an ellipsis, by display columns, and the progress stays on its own line.
- **The summary saves the info field.** Every `s` summary pass writes the video description as a `.txt` beside the text, whatever the stored info field setting says, and the run reports `summary - info field saved`. The description carries the context and links the text refers to. The sound fallback carries the flag too.
- **Documentation.** The README says the summary saves the description beside the text.

The menu rows, the settings schema (18 keys), the argument set and the bundled payloads are unchanged.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytdlp-cli-v2.13.0-windows.zip` | 42.3 MB | Windows x86_64: ytdlp.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.13.0-windows-setup.exe` | 34.5 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytdlp` on PATH, with an uninstaller. |
| `ytdlp-cli-v2.13.0-windows-arm64.zip` | 45.5 MB | Windows on arm64: the arm64 ytdlp.exe, the arm64 yt-dlp onedir tree, the arm64 srtstripper and the x64 ffmpeg under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytdlp-cli-v2.13.0-linux.tar.gz` | 62.2 MB | Linux x86_64: ytdlp, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.13.0-linux-arm64.tar.gz` | 60.6 MB | Linux arm64: the arm64 ytdlp, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.13.0-linux-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytdlp-cli-v2.13.0-linux-arm64-musl.tar.gz` | 2.1 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytdlp-cli-v2.13.0-macos-arm64.pkg` | 70.4 MB | macOS installer for Apple silicon: ytdlp, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The two musl bundles ship no third-party binaries.

## Checksums

```
e3d8d061c4fb00fe6914249a9f587a8b600a24137642d1ced1376f292eb5b0af  ytdlp-cli-v2.13.0-linux-arm64-musl.tar.gz
f046695701fe000e9df40971971a8038a3426c9a61fe18f1b549d9af70dcee57  ytdlp-cli-v2.13.0-linux-arm64.tar.gz
75dd268972c896c32567e838b5c0b6745f004bfd2ece53a043a0fbbe09b7c7aa  ytdlp-cli-v2.13.0-linux-musl.tar.gz
30c883ccff57e354e1f7758b4ef7a89914b89894b221cbc294e33a896843086f  ytdlp-cli-v2.13.0-linux.tar.gz
55d91af1cee9eed3efd854f5655e0a6a58d0856762ecaafba1a646aeb62e961a  ytdlp-cli-v2.13.0-macos-arm64.pkg
dea932a919b40f7910e76a239c0c1e1ad2c8129c49fc629d3bbe3739ae358de5  ytdlp-cli-v2.13.0-windows-arm64.zip
4bd46aba212b32efb7d0f6ed4fc4831439aa45d2d78d222c1b98e37a3171a889  ytdlp-cli-v2.13.0-windows-setup.exe
71f03b4f92165c25199aa4e8a6555d045baf34330e93a24ce0257f3bd9584ed5  ytdlp-cli-v2.13.0-windows.zip
```

No release publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48058898715 on ecd7374; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images, and the windows arm64 job asserted the extracted exe imports no vcruntime or msvcp entry. rust.yml run 48058899171 on the same commit is green on windows, ubuntu and macos, including fmt, clippy with warnings denied, the unit tests, the PE import assertions and the dependency audit.

Local proof from the CI bytes: the windows zip expands with 139 `_internal` files and both `resources/` images, answers selftest 186/0, and reads FileVersion 2.13.0.0; the windows arm64 zip carries 135 `_internal` files and both images, reads FileVersion 2.13.0.0, and its import table lists only system DLLs. The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 85196f96...). The linux arm64 tar carries 145 `_internal` files and both images, with ffmpeg 6e7b1d7d... and srtstripper 25b2ca6e...; its aarch64 binaries run on the arm runner only. The musl tar is static-pie, carries `bin/srtstripper` (0a1a7ae0...) and both images, and answers selftest 186/0; the arm64 musl tar is a static aarch64 binary with srtstripper 9218bb78..., proven by its CI job. The macOS pkg installed, answered selftest 186/0, passed the payload digest and arm64-slice checks and uninstalled through the shipped script on the macOS runner.

The linux release build ran the summary end to end against the scripted yt-dlp stand-in: `summary - text saved`, `summary - text ready` and `summary - info field saved` printed, and `video.txt` carried the description and its link.

The bundles carry the README and both images of the build commit: README.md 8e7544f4..., `resources/screenshot ytdlp-cli.png` 3e6c9128... and `resources/archify flow ytdlp-cli.png` b91bd710... equal the repository files.

The suite at this commit is 230 lib tests (228 passing, 2 ignored) and three integration suites, all green locally.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
