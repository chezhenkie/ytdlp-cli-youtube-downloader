# ytsumrizer v2.15.2

The url list fix. The features, menu, keys, settings schema (18 keys) and arguments are the same as v2.15.1; the payloads are unchanged.

## What changed vs v2.15.1

- **The url list hint says what the split rule is.** The batch screen now reads `urls - spaces or commas separate, empty line starts`, and the notice under the box reads `from the clipboard, separated by spaces or commas.` A bare `0` token no longer appears in the copy; if one arrives in a paste it is skipped as a non-link.
- **The batch hint fits the frame.** The line is 53 columns inside the 64-column text width, so a narrow terminal does not wrap it onto an extra line.
- **A clipboard list looks like menu row 1.** The `0`, `a`, `v` and `s` keys repaint the menu before each link, so finished runs no longer stack up and scroll the screen away. Long links in the numbered list and in the `url i of n` header are cut to the box width.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytsumrizer-v2.15.2-windows.zip` | 42.3 MB | Windows x86_64: ytsumrizer.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the statically linked srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.2-windows-setup.exe` | 34.5 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytsumrizer` on PATH, with an uninstaller. |
| `ytsumrizer-v2.15.2-windows-arm64.zip` | 45.6 MB | Windows on arm64: the arm64 ytsumrizer.exe, the arm64 yt-dlp onedir tree, the arm64 static srtstripper and the x64 ffmpeg under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytsumrizer-v2.15.2-linux.tar.gz` | 62.2 MB | Linux x86_64: ytsumrizer, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.2-linux-arm64.tar.gz` | 60.6 MB | Linux arm64: the arm64 ytsumrizer, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.2-linux-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytsumrizer-v2.15.2-linux-arm64-musl.tar.gz` | 2.1 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytsumrizer-v2.15.2-macos-arm64.pkg` | 70.4 MB | macOS installer for Apple silicon: ytsumrizer, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The two musl bundles ship no third-party binaries.

## Checksums

```
91375938807352a1afd5bf7ca5391d72aeb72186dddfa2ec68d2f7daaa966783  ytsumrizer-v2.15.2-linux-arm64-musl.tar.gz
e5e6fa344237c65294c68d24f665f5f2831110fc4bc075d09318e7613cfe79d8  ytsumrizer-v2.15.2-linux-arm64.tar.gz
1b829ea6cf2c0ef72fa94e242408c3054d433cdaf892c854861c82f1fb2ed889  ytsumrizer-v2.15.2-linux-musl.tar.gz
657cc607cb7d458483091b829de5cd6bae629ddb9f289fa51ff092dd52320dd5  ytsumrizer-v2.15.2-linux.tar.gz
a7c94566a16de302bebeeb05cfcc7101ef2f3c41701337d2d1dfc545ce02b8c6  ytsumrizer-v2.15.2-macos-arm64.pkg
7d297430549bfa5f85de014e4608775360644ba9e11715cd7e33e43506971a8a  ytsumrizer-v2.15.2-windows-arm64.zip
1db4e0b614b15cb4e328875629d5cbb402acb02bd90000532c3d240862ec588d  ytsumrizer-v2.15.2-windows-setup.exe
bf7a0bc759a9e2b312d39096f8e29a8047bf8846bb9c9f70cf422d849c0c04ec  ytsumrizer-v2.15.2-windows.zip
```

No release since v2.1.1 publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48343022371 on db6055e; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images; both windows jobs asserted the PE import tables of the cli and the srtstripper; the setup and pkg jobs installed, ran and uninstalled their products. rust.yml run 48343008651 on db6055e is green on windows, ubuntu and macos-15, including fmt, clippy with warnings denied, the unit tests, the three integration suites and the dependency audit.

Local proof from the CI bytes: every product hash-matches its checksum row. The windows zip expands with 139 `_internal` files and both images, answers selftest 186/0, reads FileVersion 2.15.2.0, and both its exe files pass the PE gate (the cli with 13 imports, the srtstripper with 3). The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and `--check` resolves the bundled yt-dlp and the bin ffmpeg; its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 7cf020eb...). The musl tar is static-pie with only bin/srtstripper (8e7010cb...) and answers selftest 186/0. The bundles carry the README and both images of the build commit: README.md faec46ac..., `resources/screenshot ytsumrizer.png` 90a65d9f... and `resources/archify flow ytsumrizer.png` b91bd710... equal the repository files.

The suite at this commit is 242 lib tests (240 passing, 2 ignored) and three integration suites, all green.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
