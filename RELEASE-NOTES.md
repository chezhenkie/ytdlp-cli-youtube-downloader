# ytdlp cli v2.12.0

A feature release. A download names the video above its progress line, and item 1's mode question now stays inside the menu box.

## What changed vs v2.11.1

- **The download names the file it fetches.** The stage reads the resolved path yt-dlp reports when the media transfer starts and prints the name once above the progress line, so a run in flight says what it downloads. The extension and the `.fNNN` stream suffix of a merged download are dropped; a repeated name prints once; the line is console-safe like the other scraped lines.
- **Item 1's mode question stays in the box.** It ran past the right edge, so the four choices print on the first line and the prompt on the second. The keys, the enter default and the repeat on an unknown answer are unchanged.
- **Documentation.** requirements.md at the repository root lists what a machine needs to run a release bundle: supported systems, runtime payloads, disk and network.

The menu rows, the settings schema (18 keys), the argument set and the bundled payloads are unchanged.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytdlp-cli-v2.12.0-windows.zip` | 42.3 MB | Windows x86_64: ytdlp.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.12.0-windows-setup.exe` | 34.5 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytdlp` on PATH, with an uninstaller. |
| `ytdlp-cli-v2.12.0-windows-arm64.zip` | 45.5 MB | Windows on arm64: the arm64 ytdlp.exe, the arm64 yt-dlp onedir tree, the arm64 srtstripper and the x64 ffmpeg under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytdlp-cli-v2.12.0-linux.tar.gz` | 62.2 MB | Linux x86_64: ytdlp, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.12.0-linux-arm64.tar.gz` | 60.6 MB | Linux arm64: the arm64 ytdlp, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.12.0-linux-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytdlp-cli-v2.12.0-linux-arm64-musl.tar.gz` | 2.1 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytdlp-cli-v2.12.0-macos-arm64.pkg` | 70.4 MB | macOS installer for Apple silicon: ytdlp, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The two musl bundles ship no third-party binaries.

## Checksums

```
51aa320ee8151b9ddc5de32b38d475116f0423f1c63b7031c65d01ef83d07f06  ytdlp-cli-v2.12.0-linux-arm64-musl.tar.gz
0534c587683eb53fafbec126b9150a05671c56cbf5909fecca969266124f6470  ytdlp-cli-v2.12.0-linux-arm64.tar.gz
c09366c4b628822d208d526d5ec976f1af6422ab105ca6987ac6b45d5e78830b  ytdlp-cli-v2.12.0-linux-musl.tar.gz
0b8051d7d9f92a62b5744eec18425edbe33e379ae0d8a3aac8856d6226c653cf  ytdlp-cli-v2.12.0-linux.tar.gz
ec6b2bcfd7e73b8301f5641b19fac48e8480d43d873edefe010e8b7c369e7fa4  ytdlp-cli-v2.12.0-macos-arm64.pkg
f00adb93e75e5a33841d79b52d03351152e23a488212d45ff3b8a14841f9c45a  ytdlp-cli-v2.12.0-windows-arm64.zip
16d30768a74c96797d69ad7e94f1bf89a3554105d0f907beed7d49e4b9c35167  ytdlp-cli-v2.12.0-windows-setup.exe
cbeca258a54d12765f0de960975aa99fea78f26ed80d5bebfc5b0f5a009cbdf7  ytdlp-cli-v2.12.0-windows.zip
```

No release publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48053273780 on 00873bd; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images, and the windows arm64 job asserted the extracted exe imports no vcruntime or msvcp entry. rust.yml run 48053268698 on the same commit is green on windows, ubuntu and macos, including fmt, clippy with warnings denied, the unit tests, the PE import assertions and the dependency audit.

Local proof from the CI bytes: the windows zip expands with 139 `_internal` files and both `resources/` images, answers selftest 186/0, and reads FileVersion 2.12.0.0; the windows arm64 zip carries 135 `_internal` files and both images, reads FileVersion 2.12.0.0, and its import table lists only system DLLs. The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 85196f96...). The linux arm64 tar carries 145 `_internal` files and both images, with ffmpeg 6e7b1d7d... and srtstripper 25b2ca6e...; its aarch64 binaries run on the arm runner only. The musl tar is static-pie, carries `bin/srtstripper` (0a1a7ae0...) and both images, and answers selftest 186/0; the arm64 musl tar is a static aarch64 binary with srtstripper 9218bb78..., proven by its CI job. The macOS pkg installed, answered selftest 186/0, passed the payload digest and arm64-slice checks and uninstalled through the shipped script on the macOS runner.

The bundles carry the README and both images of the build commit: README.md a529a3d0..., `resources/screenshot ytdlp-cli.png` 3e6c9128... and `resources/archify flow ytdlp-cli.png` b91bd710... equal the repository files.

The suite at this commit is 228 lib tests (226 passing, 2 ignored) and three integration suites, all green locally.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
