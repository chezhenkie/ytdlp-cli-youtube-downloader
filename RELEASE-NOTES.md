# ytsumrizer v2.15.0

The first release under the ytsumrizer name. The download behavior is unchanged from v2.14.1: the menu, the keys, the summary and subtitle passes, the settings schema (18 keys), the argument set and the bundled payloads are the same. The names moved.

## What changed vs v2.14.1

- **The binary is ytsumrizer.** `ytsumrizer` (`ytsumrizer.exe` on Windows) replaces `ytdlp`; the crate, the lib and the Windows file metadata carry the new name.
- **The install paths are new.** Windows installs to `%LOCALAPPDATA%\Programs\ytsumrizer`; macOS installs to `/usr/local/ytsumrizer` with `/usr/local/bin/ytsumrizer`; `install.sh` uses `~/.local/share/ytsumrizer` and `~/.local/bin/ytsumrizer`.
- **The data folders are new.** Downloads go to `ytsumrizer-downloads` and the work folder is `.ytsumrizer-tmp`.
- **The repository is new.** The project and the updater read `github.com/chezhenkie/ytsumrizer`; the Pages flow is at `chezhenkie.github.io/ytsumrizer`.
- **Existing v2.14.1 installs take this release from the page once.** The old updater asks for the old asset names, so it cannot cross the rename by itself. Installs of v2.15.0 update normally.

The menu layout, the behavior and the third-party payloads are unchanged from v2.14.1.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytsumrizer-v2.15.0-windows.zip` | 42.3 MB | Windows x86_64: ytsumrizer.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.0-windows-setup.exe` | 34.5 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytsumrizer` on PATH, with an uninstaller. |
| `ytsumrizer-v2.15.0-windows-arm64.zip` | 45.5 MB | Windows on arm64: the arm64 ytsumrizer.exe, the arm64 yt-dlp onedir tree, the arm64 srtstripper and the x64 ffmpeg under Windows 11 emulation. Unpack and run; both exe files are statically linked. |
| `ytsumrizer-v2.15.0-linux.tar.gz` | 62.2 MB | Linux x86_64: ytsumrizer, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.0-linux-arm64.tar.gz` | 60.6 MB | Linux arm64: the arm64 ytsumrizer, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper and the README images. Nothing else to install. |
| `ytsumrizer-v2.15.0-linux-musl.tar.gz` | 2.2 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytsumrizer-v2.15.0-linux-arm64-musl.tar.gz` | 2.1 MB | Alpine and other musl systems on arm64: the arm64 cli, the static musl arm64 srtstripper and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytsumrizer-v2.15.0-macos-arm64.pkg` | 70.4 MB | macOS installer for Apple silicon: ytsumrizer, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary. The two musl bundles ship no third-party binaries.

## Checksums

```
e806117020abdb2ff433353e368060d2dc3cf1ef574730d81fdb9304bb146a1d  ytsumrizer-v2.15.0-linux-arm64.tar.gz
2ec7cb49d2f476c42c816e655c282a874b073aa1f18c714e446182c6cf788047  ytsumrizer-v2.15.0-linux-arm64-musl.tar.gz
bc60c7ec1e424363a85ffd00451dde83b0810efe820317e673d52b1e74fbf1f3  ytsumrizer-v2.15.0-linux.tar.gz
d4c41fdfc4aceb5e982f68d929409638862dabecec27493d7231d8d640bf0dcf  ytsumrizer-v2.15.0-linux-musl.tar.gz
a7fd057b6844803d29f9e8504061b6fb93114c8a2d746ceba1bc158e9ac2a03c  ytsumrizer-v2.15.0-macos-arm64.pkg
986d33f791dc699f37d9b253c2d4603fe27c870d61b36e80d9a0bd36513d6e53  ytsumrizer-v2.15.0-windows-arm64.zip
bd2865046c948116d0531d6642dd0aedaf06d6d1873a5166e6c5226880320b8e  ytsumrizer-v2.15.0-windows-setup.exe
771ed2568fe04e57f44f70a18d363431119ec47c1784afbdda59f95b2e005ad5  ytsumrizer-v2.15.0-windows.zip
```

No release since v2.1.1 publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48171684418 on 6c2a9c4; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images, and the windows arm64 job asserted the extracted exe imports no vcruntime or msvcp entry. rust.yml run 48171677080 on the same commit is green on windows, ubuntu and macos, including fmt, clippy with warnings denied, the unit tests, the PE import assertions and the dependency audit.

Local proof from the CI bytes: every product hash-matches its checksum row. The windows zip expands with 139 `_internal` files and both `resources/` images, answers selftest 186/0, and reads FileVersion 2.15.0.0. The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 85196f96...). The bundles carry the README and both images of the build commit: README.md fbd82181..., `resources/screenshot ytsumrizer.png` 90a65d9f... and `resources/archify flow ytsumrizer.png` b91bd710... equal the repository files.

The suite at this commit is 233 lib tests (231 passing, 2 ignored) and three integration suites, all green locally.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
