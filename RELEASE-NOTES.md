# ytdlp cli v2.14.0

A menu release. The box loses its grey side bars, the key block gains a light blue clipboard line and a copied grey rule, and the summary asks before it downloads sound.

## What changed vs v2.13.1

- **The menu key block is barless.** The grey side bars are gone from every row, the header title line and the escape line. A light blue centered line, `press for direct download from clipboard:`, opens the block above `s`, and a grey rule copied from the box bottom closes it between `0` and row 1. The `0` row reads `press zero '0' for video and subtitles` and the `a` row `press 'a' for audio only`.
- **The summary asks before it downloads sound.** When the subtitle pass leaves no text, `s` asks `no download possible - download audio only for transcribing? y/n:`. `y` runs the audio-only pass with the configured audio format and the info field; `n`, enter or end of input ends the summary with `summary - no text, audio download skipped` and no media download. The automatic fallback is gone, and the `a` key remains the direct audio route.

The settings schema (18 keys), the argument set, the subprocess argv and the bundled payloads are unchanged from v2.13.1. The two notice lines under the box and the hint block are unchanged.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytdlp-cli-v2.14.0-windows.zip` | 42.2 MB | Windows x86_64: ytdlp.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.14.0-windows-setup.exe` | 34.5 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytdlp` on PATH, with an uninstaller. |
| `ytdlp-cli-v2.14.0-windows-arm64.zip` | 45.5 MB | Windows on arm64: the arm64 ytdlp.exe, the arm64 yt-dlp onedir tree, the arm64 srtstripper and the x64 ffmpeg under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytdlp-cli-v2.14.0-linux.tar.gz` | 62.2 MB | Linux x86_64: ytdlp, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.14.0-linux-arm64.tar.gz` | 60.6 MB | Linux arm64: the arm64 ytdlp, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.14.0-linux-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytdlp-cli-v2.14.0-linux-arm64-musl.tar.gz` | 2.1 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytdlp-cli-v2.14.0-macos-arm64.pkg` | 70.4 MB | macOS installer for Apple silicon: ytdlp, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The two musl bundles ship no third-party binaries.

## Checksums

```
446f032b1f1e7a889ee65934883f600aeb427c650bfbaf3d129d0ca8ec276315  ytdlp-cli-v2.14.0-linux-arm64.tar.gz
aa48151ea13fb7b59270b14627075f33220fd1a77297d264f1318b6cd1ba3f12  ytdlp-cli-v2.14.0-linux-arm64-musl.tar.gz
9a1b0dc69260b1c167685f4f1773dab4801ce838f603c55960a0e13812dd5f80  ytdlp-cli-v2.14.0-linux.tar.gz
df26e698c3b78942822632567d6ee6eeb1c661721202033e0aefa11a3de0139a  ytdlp-cli-v2.14.0-linux-musl.tar.gz
d20d213a45e28cba49bf652d65822169412cd1e2ee3f1cc14f927d3a8ed46b0b  ytdlp-cli-v2.14.0-macos-arm64.pkg
e64901ecb2b1eab1c64727c6f3017950bb96b726385712335eef1ea87622486a  ytdlp-cli-v2.14.0-windows-arm64.zip
dc3d3c44ad7d1d5a4db078f9bab785165c79c61c04655107fda5feceb7b35dc2  ytdlp-cli-v2.14.0-windows-setup.exe
c5c939d9673bcb6ecab3e3eaa88968fa04baaa75619073e337c977f7faf24d9d  ytdlp-cli-v2.14.0-windows.zip
```

No release publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48078914981 on 33b85d2; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images, and the windows arm64 job asserted the extracted exe imports no vcruntime or msvcp entry. rust.yml run 48078894752 on the same commit is green on windows, ubuntu and macos, including fmt, clippy with warnings denied, the unit tests, the PE import assertions and the dependency audit.

Local proof from the CI bytes: every product hash-matches its checksum row. The windows zip expands with 139 `_internal` files and both `resources/` images, answers selftest 186/0, and reads FileVersion 2.14.0.0. The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 85196f96...).

The bundles carry the README and both images of the build commit: README.md 1e3fa1ff..., `resources/screenshot ytdlp-cli.png` 90a65d9f... and `resources/archify flow ytdlp-cli.png` b91bd710... equal the repository files.

The suite at this commit is 232 lib tests (230 passing, 2 ignored) and three integration suites, all green locally.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
