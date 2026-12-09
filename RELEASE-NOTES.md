# ytsumrizer v2.15.3

The subtitle failure message. The features, menu, keys, settings schema (18 keys), arguments and payloads are the same as v2.15.2.

## What changed vs v2.15.2

- **A failed subtitle pass prints one line.** The run now says `subtitles - could not download (video kept)` and nothing else. The classified reason line and the `yt-dlp wording not recognized - please report` note are gone. A pass that keeps the subtitle files it wrote still lists the languages and the classified reason.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytsumrizer-v2.15.3-windows.zip` | 42.4 MB | Windows x86_64: ytsumrizer.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the statically linked srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.3-windows-setup.exe` | 34.6 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytsumrizer` on PATH, with an uninstaller. |
| `ytsumrizer-v2.15.3-windows-arm64.zip` | 45.7 MB | Windows on arm64: the arm64 ytsumrizer.exe, the arm64 yt-dlp onedir tree, the arm64 static srtstripper and the x64 ffmpeg under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytsumrizer-v2.15.3-linux.tar.gz` | 62.4 MB | Linux x86_64: ytsumrizer, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.3-linux-arm64.tar.gz` | 60.7 MB | Linux arm64: the arm64 ytsumrizer, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.3-linux-musl.tar.gz` | 2.4 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytsumrizer-v2.15.3-linux-arm64-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytsumrizer-v2.15.3-macos-arm64.pkg` | 70.6 MB | macOS installer for Apple silicon: ytsumrizer, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The two musl bundles ship no third-party binaries.

## Checksums

```
e6d6ae52b42c412b06f0da051e36392b9936c746755aa47000f2f751178172e2  ytsumrizer-v2.15.3-linux-arm64-musl.tar.gz
584ea4d23cf6b41fe0428faa2c2ec86130c1c055a5a403d54fbcc0db65a8ddae  ytsumrizer-v2.15.3-linux-arm64.tar.gz
50eb8317c947c5197f3dab8938d4faba68e19516a39aaef8d11816eb487f9fe2  ytsumrizer-v2.15.3-linux-musl.tar.gz
cf9fbe72433f1b7c3b83d86c7f03f6d82bf1fb72ae1784d9f15430b7f0a2889b  ytsumrizer-v2.15.3-linux.tar.gz
52d4521d85968b34951863827e1a6cdbdf25ac0278040fa3ba4817a5fc4d0020  ytsumrizer-v2.15.3-macos-arm64.pkg
580a803c141e58145dc9683494c4c72926f65275f346257f990ae3201072604e  ytsumrizer-v2.15.3-windows-arm64.zip
83b0c3472a54bf50dc7046daa0e9d51767f9fe7c4ed5ff534d0315933e158edd  ytsumrizer-v2.15.3-windows-setup.exe
d592dc1847df3c556b8e50afa43a06ff89c1c5a71dbcf5b0c14e78a50b770b2a  ytsumrizer-v2.15.3-windows.zip
```

No release since v2.1.1 publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48382669964 on c143e67; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images; both windows jobs asserted the PE import tables of the cli and the srtstripper; the setup and pkg jobs installed, ran and uninstalled their products. rust.yml run 48380371575 on c143e67 is green on windows, ubuntu and macos-15, including fmt, clippy with warnings denied, the unit tests, the three integration suites and the dependency audit.

Local proof from the CI bytes: every product hash-matches its checksum row. The windows zip expands with 139 `_internal` files and both images, answers selftest 186/0, reads FileVersion 2.15.3.0, and both its exe files pass the PE gate (the cli with 13 imports, the srtstripper with 3). The windows arm64 zip carries 135 `_internal` files and both images, reads FileVersion 2.15.3.0, and both its exe files pass the PE gate (the cli with 12 imports, the srtstripper with 3). The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and `--check` resolves the bundled yt-dlp and the bin ffmpeg; its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 7cf020eb...). The linux arm64 tar carries 145 `_internal` files and both images, and its payloads hash to the pins (ffmpeg 6e7b1d7d..., srtstripper 8320b0f4...). The musl tar is static-pie with only bin/srtstripper (8e7010cb...) and answers selftest 186/0. The arm64 musl tar is a static aarch64 binary with only bin/srtstripper (ccca994e...). The macOS pkg installed, ran and uninstalled on its runner. The bundles carry the README and both images of the build commit: README.md faec46ac..., `resources/screenshot ytsumrizer.png` 30b77113... and `resources/archify flow ytsumrizer.png` 08871478... equal the repository files.

The suite at this commit is 242 lib tests (240 passing, 2 ignored) and three integration suites, all green.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
