# ytsumrizer v2.16.0

The agent-skill modes. The menu, keys, settings schema (18 keys), payloads and packaged selftest (186 checks) are the same as v2.15.3, apart from the md converter exe in the Windows bundles' resources/.

## What changed vs v2.15.3

- **Summary mode with a copy step.** `ytsumrizer -s --copy-to <folder> <urls...>` downloads and strips the subtitles for each link and copies the stripped alpha text and the description text into the folder under their existing names. The originals stay in the downloads folder. A link with no subtitle text copies the placeholder alpha and ends rc 1 while later links still run; the mode never asks the audio-only question.
- **Markdown conversion mode.** `ytsumrizer --mdconvert <markdown paths...>` (shorthand `-md`) runs the converter bundled in `resources/` and saves the html beside each markdown file. The mode deletes any stale html first and reports only html it actually produced. During development the converter is the Windows x86_64 build, so only the Windows bundles carry it; on Linux and macOS the mode reports the converter not found until per-platform builds land.
- **Cleanup mode.** `ytsumrizer --convertok <paths...>` deletes the files a summary run downloaded and stripped - the alpha text, the subtitle file and the description text - inside the downloads folder, and nothing outside it. Media files for the same video survive.
- **The skill.** The repository ships `agent-skill/SKILL.md`, the skill an agent follows to run the three calls in order, write one summary markdown per video and clean up. `--update` does not refresh `resources/`, so the converter changes only when a bundle is reinstalled.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytsumrizer-v2.16.0-windows.zip` | 43.4 MB | Windows x86_64: ytsumrizer.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the statically linked srtstripper, the bundled md converter and the README images. Nothing else to install. |
| `ytsumrizer-v2.16.0-windows-setup.exe` | 35.3 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytsumrizer` on PATH, with an uninstaller. |
| `ytsumrizer-v2.16.0-windows-arm64.zip` | 46.7 MB | Windows on arm64: the arm64 ytsumrizer.exe, the arm64 yt-dlp onedir tree, the arm64 static srtstripper, the x64 ffmpeg and the x64 md converter under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytsumrizer-v2.16.0-linux.tar.gz` | 62.4 MB | Linux x86_64: ytsumrizer, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.16.0-linux-arm64.tar.gz` | 60.7 MB | Linux arm64: the arm64 ytsumrizer, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.16.0-linux-musl.tar.gz` | 2.4 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytsumrizer-v2.16.0-linux-arm64-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytsumrizer-v2.16.0-macos-arm64.pkg` | 70.6 MB | macOS installer for Apple silicon: ytsumrizer, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary, the md converter included. The two musl bundles ship no third-party binaries; the Linux and macOS bundles ship no converter during development.

## Checksums

```
8f2e33f8266175247ec9d2813f0cbf546096f68e90b00914e1bb1afa3cb91947  ytsumrizer-v2.16.0-linux-arm64-musl.tar.gz
baf1a6765892821c745b672409c64447e3ba71d5f3e4d36e078f60b00927b753  ytsumrizer-v2.16.0-linux-arm64.tar.gz
76ad151f32cdbdcda13f9c6d0068abf357a7fac05e5a6ee495fc726c08ebaab0  ytsumrizer-v2.16.0-linux-musl.tar.gz
c630626d3526fb4dd8ff26d8114ece235f35f5f4252659521e0eb07252559c64  ytsumrizer-v2.16.0-linux.tar.gz
8ac2beb2e5135bd314097bd71ab4ece1d8e5dd2c303d7e8d7e092e081b8f612b  ytsumrizer-v2.16.0-macos-arm64.pkg
6359a34fa597edd35063d75a11af82360c9a0b0cad2c5e75a7a010f3d9ddff34  ytsumrizer-v2.16.0-windows-arm64.zip
d22b8c9a1c740edbd2a1a9af707cb051fc69e8bdf9f4ee22786f4007415733fa  ytsumrizer-v2.16.0-windows-setup.exe
7dc8639aac561b15d368130960da969dc9da255cd83fd704786da716f5b34075  ytsumrizer-v2.16.0-windows.zip
```

No release since v2.1.1 publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48525731834 on ba43d9a; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images; the three windows proofs ran the bundled converter on a markdown fixture and asserted the html lands, and every non-windows stage asserted the converter exe is absent from its payload. Both windows jobs asserted the PE import tables of the cli and the srtstripper; the setup and pkg jobs installed, ran and uninstalled their products. rust.yml run 48525725239 on ba43d9a is green on windows, ubuntu and macos-15, including fmt, clippy with warnings denied, the unit tests, the three integration suites and the dependency audit.

Local proof from the CI bytes: every product hash-matches its checksum row. The windows zip expands with 139 `_internal` files, both images and the converter exe, answers selftest 186/0, reads FileVersion 2.16.0.0, and both its exe files pass the PE gate (the cli with 13 imports, the srtstripper with 3); its `--mdconvert` converted a fixture markdown. The windows arm64 zip carries 135 `_internal` files, both images and the converter exe, reads FileVersion 2.16.0.0, and both its exe files pass the PE gate (the cli with 12 imports, the srtstripper with 3). The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and `--check` resolves the bundled yt-dlp and the bin ffmpeg; its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 7cf020eb...). The linux arm64 tar carries 145 `_internal` files and both images, and its payloads hash to the pins (ffmpeg 6e7b1d7d..., srtstripper 8320b0f4...); no non-windows tar carries the converter exe. The musl tar is static-pie with only bin/srtstripper (8e7010cb...) and answers selftest 186/0. The arm64 musl tar is a static aarch64 binary with only bin/srtstripper (ccca994e...). The macOS pkg installed, ran and uninstalled on its runner. The bundles carry the README and both images of the build commit: README.md 62a8ca26..., `resources/screenshot ytsumrizer.png` 30b77113... and `resources/archify flow ytsumrizer.png` 08871478... equal the repository files.

The suite at this commit is 265 lib tests (263 passing, 2 ignored) and three integration suites, all green.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. The bundled md converter is MIT, copyright 2026 westercoder (see THIRD-PARTY-NOTICES.md). yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
