# ytdlp cli v2.13.1

A fix release. The updater's release page line fits the console without its scheme, and the saved-file line names the media instead of the info field. Everything else is v2.13.0.

## What changed vs v2.13.0

- **The release page line fits.** It printed the full URL, 76 columns with its indent, and left the box; the line now prints `github.com/chezhenkie/ytdlp-cli-youtube-downloader/releases`, 68 columns, and a browser opens it as https.
- **The saved-file line names the media.** With the description written beside the media, the newest-file report could pick the `.description` (0 MB) when both shared an mtime. The report now skips the `.description` and `.txt` sidecars, so `done - ...` names the video or the audio.

The menu rows, the settings schema (18 keys), the argument set and the bundled payloads are unchanged from v2.13.0.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytdlp-cli-v2.13.1-windows.zip` | 42.3 MB | Windows x86_64: ytdlp.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.13.1-windows-setup.exe` | 34.5 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytdlp` on PATH, with an uninstaller. |
| `ytdlp-cli-v2.13.1-windows-arm64.zip` | 45.5 MB | Windows on arm64: the arm64 ytdlp.exe, the arm64 yt-dlp onedir tree, the arm64 srtstripper and the x64 ffmpeg under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytdlp-cli-v2.13.1-linux.tar.gz` | 62.2 MB | Linux x86_64: ytdlp, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.13.1-linux-arm64.tar.gz` | 60.6 MB | Linux arm64: the arm64 ytdlp, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytdlp-cli-v2.13.1-linux-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytdlp-cli-v2.13.1-linux-arm64-musl.tar.gz` | 2.1 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytdlp-cli-v2.13.1-macos-arm64.pkg` | 70.4 MB | macOS installer for Apple silicon: ytdlp, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The two musl bundles ship no third-party binaries.

## Checksums

```
57ceba40ef8dc62ec3f76904d81edb8a2a3c61826904d45823b791eb85a52cbe  ytdlp-cli-v2.13.1-linux-arm64-musl.tar.gz
3197039305c0a5305d1d1783acf03ba73f76b2d8b10fd6252c0ff8c1e7e6d158  ytdlp-cli-v2.13.1-linux-arm64.tar.gz
cb42e09de98949e206c09a8aefca963be854f3611eed4b28e775b0099ecf8869  ytdlp-cli-v2.13.1-linux-musl.tar.gz
a3ad80a77880ba17f1daf876fb28b964d929de5081a36c24a03392e392b1e24b  ytdlp-cli-v2.13.1-linux.tar.gz
b827764966e799ab3c1a54f5b5667e3d06ef57311fe44c21baf4f188c5c97f86  ytdlp-cli-v2.13.1-macos-arm64.pkg
74e20face06f453f14ab873c2476cdb15ca63aef255c39132f06353bd7403f8b  ytdlp-cli-v2.13.1-windows-arm64.zip
d517e1499c59263453b7ed6dd28eb3cc753f6fa97ea6d18682ed80ed5cb07526  ytdlp-cli-v2.13.1-windows-setup.exe
a4cf18206cd4c3f952402b4a137e952e954f6dbc170e43ff9324f11bc155bdc4  ytdlp-cli-v2.13.1-windows.zip
```

No release publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48063421853 on 79bb698; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images, and the windows arm64 job asserted the extracted exe imports no vcruntime or msvcp entry. rust.yml run 48063421694 on the same commit is green on windows, ubuntu and macos, including fmt, clippy with warnings denied, the unit tests, the PE import assertions and the dependency audit.

Local proof from the CI bytes: the windows zip expands with 139 `_internal` files and both `resources/` images, answers selftest 186/0, and reads FileVersion 2.13.1.0. The linux cli carries `github.com/chezhenkie/ytdlp-cli-youtube-downloader/releases` once and the `https://` form nowhere, and its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 85196f96...). All eight files hash-match the checksum block.

The bundles carry the README and both images of the build commit: README.md f9801fb5..., `resources/screenshot ytdlp-cli.png` 3e6c9128... and `resources/archify flow ytdlp-cli.png` b91bd710... equal the repository files.

The suite at this commit is 230 lib tests (228 passing, 2 ignored) and three integration suites, all green locally.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
