# ytdlp cli v2.14.1

A summary fix release. The prompt fits a narrow console and takes yes and no, and a summary with no subtitle file leaves an alpha text cue for a reading agent. Everything else is v2.14.0.

## What changed vs v2.14.0

- **The summary prompt fits.** It read 68 columns and wrapped below 68; it now reads `no download possible - audio only for transcribing? y/n:` at 59 columns.
- **The summary prompt takes yes and no.** `y`, `yes`, `on` and `1` start the audio-only pass; `n`, `no`, `off`, `0`, an empty line and anything else skip it.
- **A summary with no subtitles leaves an alpha cue.** When the subtitle pass writes no file, the run writes the name the stripper would have used, `<title>.<lang> - alpha.txt`, with one line, `no subtitles available`, before it asks the audio question. A reading agent can take the outcome from that file.

The menu layout, the settings schema (18 keys), the argument set, the subprocess argv and the bundled payloads are unchanged from v2.14.0.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytdlp-cli-v2.14.1-windows.zip` | 42.3 MB | Windows x86_64: ytdlp.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.14.1-windows-setup.exe` | 34.5 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytdlp` on PATH, with an uninstaller. |
| `ytdlp-cli-v2.14.1-windows-arm64.zip` | 45.5 MB | Windows on arm64: the arm64 ytdlp.exe, the arm64 yt-dlp onedir tree, the arm64 srtstripper and the x64 ffmpeg under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytdlp-cli-v2.14.1-linux.tar.gz` | 62.2 MB | Linux x86_64: ytdlp, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.14.1-linux-arm64.tar.gz` | 60.6 MB | Linux arm64: the arm64 ytdlp, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.14.1-linux-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytdlp-cli-v2.14.1-linux-arm64-musl.tar.gz` | 2.1 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytdlp-cli-v2.14.1-macos-arm64.pkg` | 70.4 MB | macOS installer for Apple silicon: ytdlp, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The two musl bundles ship no third-party binaries.

## Checksums

```
103fc554b84871ab7a13ac7e86577a193222b7805e53743efa40ea685f278204  ytdlp-cli-v2.14.1-linux-arm64.tar.gz
175b3d5496358ff1f26afd8e186d05642017c7912fe641f0a7af5b039a86b7f3  ytdlp-cli-v2.14.1-linux-arm64-musl.tar.gz
07c19063e6cfc313e20eaba31ab9a6bce4dd6de7a567115b62ab7d52b63ea0b0  ytdlp-cli-v2.14.1-linux.tar.gz
7379dc40f15261abffaa82e49bdc90dfa8a54dc2aaf4d03cab2d3fd29e8cc040  ytdlp-cli-v2.14.1-linux-musl.tar.gz
37660baa69052916797330951dbe4119f984c0a6247b542c8119c31efa6aa3d1  ytdlp-cli-v2.14.1-macos-arm64.pkg
e001b05e084ba07f22b77df043e5d10a599f226c87bace21e5eebf247dfafed9  ytdlp-cli-v2.14.1-windows-arm64.zip
0b0cac0c71bba3600faea3d789d9d8eb6fabc48e24a12ddba94af836f2c8097e  ytdlp-cli-v2.14.1-windows-setup.exe
aa02798f97bf9b16241a36424ec96b981ecca19f212a1149956814c8a1dbac09  ytdlp-cli-v2.14.1-windows.zip
```

No release publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48157733931 on 4b9d81d; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images, and the windows arm64 job asserted the extracted exe imports no vcruntime or msvcp entry. rust.yml run 48157726419 on the same commit is green on windows, ubuntu and macos, including fmt, clippy with warnings denied, the unit tests, the PE import assertions and the dependency audit.

Local proof from the CI bytes: every product hash-matches its checksum row. The windows zip expands with 139 `_internal` files and both `resources/` images, answers selftest 186/0, and reads FileVersion 2.14.1.0. The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 85196f96...).

The bundles carry the README and both images of the build commit: README.md 1e3fa1ff..., `resources/screenshot ytdlp-cli.png` 90a65d9f... and `resources/archify flow ytdlp-cli.png` b91bd710... equal the repository files.

The suite at this commit is 233 lib tests (231 passing, 2 ignored) and three integration suites, all green locally.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
